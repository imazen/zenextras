//! OpenEXR decoding into zen pixel buffers, backed by the Rust `exr` crate.
//!
//! One flat RGB/RGBA part, at the largest resolution, without tone mapping,
//! exposure scaling, color conversion or alpha removal. See [`ExrDecoderConfig`]
//! for resource and cancellation semantics. The complete upstream [`Header`]
//! remains available to interpret chromaticities, windows and luminance units.
//!
//! ```no_run
//! use enough::Unstoppable;
//! use zenexr::ExrDecoderConfig;
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let bytes = std::fs::read("reference.exr")?;
//! let image = ExrDecoderConfig::new().decode(&bytes, &Unstoppable)?;
//! let pixels = image.pixels();
//! let source_header = image.header();
//! # Ok(())
//! # }
//! ```

#![forbid(unsafe_code)]

use enough::{Stop, StopReason};
use exr::meta::header::Header;
use exr::prelude::{ReadChannels, ReadLayers, SampleType};
use std::cell::RefCell;
use std::io::{self, Cursor, Read, Seek, SeekFrom};
use whereat::{At, at};
use zenpixels::{AlphaMode, CustomPrimaries, DiffuseWhite, PixelBuf, PixelFormat, Primaries};

whereat::define_at_crate_info!();

#[cfg(feature = "inventory")]
mod inventory;

/// Errors from the EXR wrapper or its upstream reader.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ExrError {
    /// The upstream reader rejected the image.
    #[error("EXR decode: {0}")]
    Decode(#[from] exr::error::Error),
    /// The file uses a layout outside the wrapper's declared surface.
    #[error("unsupported EXR: {0}")]
    Unsupported(&'static str),
    /// An input, output or pixel-count bound was exceeded.
    #[error("EXR limit exceeded: {0}")]
    LimitExceeded(&'static str),
    /// The requested operation is not compiled into this build.
    #[cfg(feature = "zencodec")]
    #[error("EXR unsupported operation: {0}")]
    UnsupportedOperation(#[from] zencodec::UnsupportedOperation),
    /// A structural inventory limit or invariant failed.
    #[cfg(feature = "zencodec")]
    #[error("EXR inventory: {0}")]
    Inventory(#[from] zencodec::inventory::InventoryError),
    /// The fallible output allocation could not be satisfied.
    #[error("EXR output allocation failed")]
    Allocation,
    /// Cooperative cancellation was requested.
    #[error("EXR stopped: {0}")]
    Stopped(StopReason),
}

/// Located wrapper result.
pub type Result<T> = std::result::Result<T, At<ExrError>>;

/// Decoded data-window pixels and their unchanged OpenEXR header.
#[derive(Debug)]
pub struct ExrImage {
    pixels: PixelBuf,
    header: Header,
}
impl ExrImage {
    /// Linear RGB/RGBA f32. Query the pixel buffer for dimensions and row stride.
    /// Negative and supernormal values are preserved; alpha remains associated.
    pub fn pixels(&self) -> &PixelBuf {
        &self.pixels
    }
    /// Source metadata, including the data-window origin and display window.
    pub fn header(&self) -> &Header {
        &self.header
    }
    /// Take the pixel buffer without copying. Read needed metadata first.
    pub fn into_pixels(self) -> PixelBuf {
        self.pixels
    }
}

/// Reusable single-part RGB/RGBA reader.
///
/// Defaults: 120 MP, 1 GiB input, 1 GiB output. Limits do not bound upstream
/// metadata/decompression scratch or total RSS. The `exr` decoder runs serially;
/// stop checks occur at I/O boundaries and before/after decode, not inside an
/// active decompression block. No conversion of color or luminance units occurs.
#[derive(Clone, Debug)]
pub struct ExrDecoderConfig {
    max_pixels: u64,
    max_input_bytes: u64,
    max_output_bytes: u64,
}
impl Default for ExrDecoderConfig {
    fn default() -> Self {
        Self::new()
    }
}
impl ExrDecoderConfig {
    /// Create a reader with the documented default bounds.
    pub fn new() -> Self {
        Self {
            max_pixels: 120_000_000,
            max_input_bytes: 1 << 30,
            max_output_bytes: 1 << 30,
        }
    }
    /// Set the maximum data-window pixel count.
    pub fn with_max_pixels(mut self, maximum: u64) -> Self {
        self.max_pixels = maximum;
        self
    }
    /// Set the maximum encoded byte count, checked before parsing metadata.
    pub fn with_max_input_bytes(mut self, maximum: u64) -> Self {
        self.max_input_bytes = maximum;
        self
    }
    /// Set the maximum output pixel bytes, checked before output allocation.
    /// This is not a cap on upstream scratch or total resident memory.
    pub fn with_max_output_bytes(mut self, maximum: u64) -> Self {
        self.max_output_bytes = maximum;
        self
    }

    /// Read and validate this wrapper's layout/size contract without decoding
    /// pixel blocks. Compression support and pixel integrity are checked by decode.
    pub fn probe(&self, data: &[u8], stop: &dyn Stop) -> Result<Header> {
        let latched = LatchedStop::new(stop);
        let stop: &dyn Stop = &latched;
        let chunks = self.open(data, stop)?;
        self.layout(chunks.headers())?;
        check_stop(stop)?;
        Ok(chunks.into_meta_data().headers.remove(0))
    }

    /// Decode the largest resolution of a single flat RGB/RGBA part. All format
    /// parsing and compression handling are delegated to `exr`; errors propagate.
    pub fn decode(&self, data: &[u8], stop: &dyn Stop) -> Result<ExrImage> {
        let latched = LatchedStop::new(stop);
        let stop: &dyn Stop = &latched;
        let chunks = self.open(data, stop)?;
        let (width, height, channels, bytes) = self.layout(chunks.headers())?;
        let header = chunks.headers()[0].clone();
        let custom_primaries = header.shared_attributes.chromaticities.and_then(|c| {
            let xy = |v: exr::math::Vec2<f32>| (v.x(), v.y());
            CustomPrimaries::new(xy(c.red), xy(c.green), xy(c.blue), xy(c.white))
        });
        let mut format = if channels == 4 {
            PixelFormat::RGBAF32_LINEAR
                .with_alpha(AlphaMode::Premultiplied)
                .map_err(|_| at!(ExrError::Unsupported("invalid associated alpha layout")))?
        } else {
            PixelFormat::RGBF32_LINEAR
        };
        format = match custom_primaries {
            Some(p) => format.with_custom_primaries(p),
            None => format.with_primaries(Primaries::Unknown),
        }
        .map_err(|_| at!(ExrError::Unsupported("incompatible RGB color")))?;
        if let Some(white) = header
            .own_attributes
            .white_luminance
            .and_then(DiffuseWhite::new)
        {
            format = format.with_diffuse_white(white);
        }
        let samples = bytes / size_of::<f32>();
        let mut storage = Vec::new();
        storage
            .try_reserve_exact(samples)
            .map_err(|_| at!(ExrError::Allocation))?;
        storage.resize(samples, 0.0_f32);
        let allocated = RefCell::new(Some(storage));
        // The single validated part creates one largest-resolution collector.
        // Supplying its already allocated storage keeps allocation fallible.
        let image = exr::image::read::read()
            .no_deep_data()
            .largest_resolution_level()
            .rgba_channels(
                |_, _| {
                    allocated
                        .borrow_mut()
                        .take()
                        .expect("single-part pixel collector")
                },
                move |samples: &mut Vec<f32>,
                      position: exr::math::Vec2<usize>,
                      (r, g, b, a): (f32, f32, f32, f32)| {
                    let start = (position.y() * width as usize + position.x()) * channels;
                    samples[start..start + channels].copy_from_slice(&[r, g, b, a][..channels]);
                },
            )
            .first_valid_layer()
            .all_attributes()
            .pedantic()
            .non_parallel()
            .from_chunks(chunks)
            .map_err(|e| upstream_error(e, stop))?;
        check_stop(stop)?;
        let samples = image.layer_data.channel_data.pixels;
        let pixels = PixelBuf::from_typed(samples, width, height, format)
            .map_err(|_| at!(ExrError::Allocation))?;
        Ok(ExrImage { pixels, header })
    }

    /// Map every byte of `data` to the structural part that holds it and say
    /// what [`decode`](Self::decode) does with it, without decoding pixels.
    ///
    /// Lists the magic number and version field, every header attribute (with
    /// its name, type, size and value as children, and any value bytes `exr`
    /// ignores), header terminators, offset tables, chunks (their coordinates,
    /// sizes and data, and the slack after a ZIP/PXR24 zlib stream), chunks no
    /// offset table references, gaps and trailing bytes. Dispositions honour
    /// this config's limits; attributes that reach only the native
    /// [`ExrImage::header`] are `Dropped`, the preview image and mip/rip levels
    /// below the largest are `Skipped`. When `decode` would reject the file,
    /// the parts it never reads say so.
    ///
    /// Malformed input still yields an inventory. Errors are cancellation,
    /// input larger than `max_input_bytes`, and an inventory past
    /// [`zencodec::inventory::DEFAULT_MAX_PARTS`].
    #[cfg(feature = "zencodec")]
    pub fn inventory(
        &self,
        data: &[u8],
        stop: &dyn Stop,
    ) -> Result<zencodec::inventory::Inventory> {
        #[cfg(feature = "inventory")]
        {
            inventory::inventory(self, data, stop)
        }
        #[cfg(not(feature = "inventory"))]
        {
            let _ = (data, stop);
            Err(at!(ExrError::UnsupportedOperation(
                zencodec::UnsupportedOperation::Inventory
            )))
        }
    }

    fn open<'a>(
        &self,
        data: &'a [u8],
        stop: &'a dyn Stop,
    ) -> Result<exr::block::reader::Reader<StoppedReader<'a>>> {
        check_stop(stop)?;
        if data.len() as u64 > self.max_input_bytes {
            return Err(at!(ExrError::LimitExceeded("input bytes")));
        }
        exr::block::read(
            StoppedReader {
                cursor: Cursor::new(data),
                stop,
            },
            true,
        )
        .map_err(|e| upstream_error(e, stop))
    }
    fn layout(&self, headers: &[Header]) -> Result<(u32, u32, usize, usize)> {
        if headers.len() != 1 {
            return Err(at!(ExrError::Unsupported("exactly one part required")));
        }
        let header = &headers[0];
        if header.deep {
            return Err(at!(ExrError::Unsupported("deep samples")));
        }
        let width = u32::try_from(header.layer_size.width())
            .map_err(|_| at!(ExrError::LimitExceeded("width")))?;
        let height = u32::try_from(header.layer_size.height())
            .map_err(|_| at!(ExrError::LimitExceeded("height")))?;
        let count = u64::from(width) * u64::from(height);
        if count == 0 || count > self.max_pixels {
            return Err(at!(ExrError::LimitExceeded("pixel count")));
        }
        let mut seen = [false; 4];
        for channel in &header.channels.list {
            let lane = match channel.name.as_slice() {
                b"R" => 0,
                b"G" => 1,
                b"B" => 2,
                b"A" => 3,
                _ => {
                    return Err(at!(ExrError::Unsupported(
                        "only R,G,B and optional A channels"
                    )));
                }
            };
            if channel.sampling != exr::math::Vec2(1, 1) {
                return Err(at!(ExrError::Unsupported("subsampled channels")));
            }
            if channel.sample_type == SampleType::U32 {
                return Err(at!(ExrError::Unsupported(
                    "UINT channels require a lossless integer output contract"
                )));
            }
            if seen[lane] {
                return Err(at!(ExrError::Unsupported("duplicate channel")));
            }
            seen[lane] = true;
        }
        if !seen[..3].iter().all(|v| *v) {
            return Err(at!(ExrError::Unsupported("R,G,B channels required")));
        }
        let channels = if seen[3] { 4 } else { 3 };
        let bytes = count
            .checked_mul(channels as u64 * 4)
            .filter(|n| *n <= self.max_output_bytes)
            .and_then(|n| usize::try_from(n).ok())
            .ok_or_else(|| at!(ExrError::LimitExceeded("output bytes")))?;
        Ok((width, height, channels, bytes))
    }
}

// Upstream I/O errors retain only text; latch the original reason across their
// error conversion and inventory's rejected-header preflight.
struct LatchedStop<'a> {
    source: &'a dyn Stop,
    reason: std::sync::OnceLock<StopReason>,
}
impl<'a> LatchedStop<'a> {
    fn new(source: &'a dyn Stop) -> Self {
        Self {
            source,
            reason: std::sync::OnceLock::new(),
        }
    }
}
impl Stop for LatchedStop<'_> {
    fn check(&self) -> std::result::Result<(), StopReason> {
        if let Some(reason) = self.reason.get() {
            return Err(*reason);
        }
        match self.source.check() {
            Ok(()) => Ok(()),
            Err(reason) => Err(*self.reason.get_or_init(|| reason)),
        }
    }
}

fn check_stop(stop: &dyn Stop) -> Result<()> {
    stop.check().map_err(|e| at!(ExrError::Stopped(e)))
}
fn upstream_error(error: exr::error::Error, stop: &dyn Stop) -> At<ExrError> {
    match stop.check() {
        Err(reason) => at!(ExrError::Stopped(reason)),
        Ok(()) => at!(ExrError::Decode(error)),
    }
}
struct StoppedReader<'a> {
    cursor: Cursor<&'a [u8]>,
    stop: &'a dyn Stop,
}
impl Read for StoppedReader<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.stop
            .check()
            .map_err(|e| io::Error::other(e.to_string()))?;
        self.cursor.read(buf)
    }
}
impl Seek for StoppedReader<'_> {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.stop
            .check()
            .map_err(|e| io::Error::other(e.to_string()))?;
        self.cursor.seek(pos)
    }
}
