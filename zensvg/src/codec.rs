//! zencodec trait implementations for zensvg.
//!
//! Provides `SvgDecoderConfig` → `SvgDecodeJob` → `SvgDecoder` implementing
//! the zencodec decoder trait hierarchy for SVG/SVGZ rendering.

use std::borrow::Cow;

use whereat::{At, at};
use zencodec::decode::{DecodeCapabilities, DecodeOutput, OutputInfo, SinkError};
use zencodec::{CodecError, ImageFormat, ImageInfo, ResourceLimits, SharedPulse};
use zenpixels::{PixelBuf, PixelFormat};

use enough::Stop;

use crate::alloc_util::AllocPref;
use crate::error::SvgError;
use crate::format::{SVG_FORMAT_DEFINITION, svg_format};
use crate::render::{FitMode, RenderOptions};

/// Lower the public zencodec [`AllocPreference`](zencodec::resources::AllocPreference) onto
/// the crate-internal [`AllocPref`]. Any unrecognized (future,
/// `#[non_exhaustive]`) variant maps to [`AllocPref::CodecDefault`] (existing
/// behavior).
fn alloc_pref_from_zencodec(pref: zencodec::resources::AllocPreference) -> AllocPref {
    match pref {
        zencodec::resources::AllocPreference::Fallible => AllocPref::Fallible,
        zencodec::resources::AllocPreference::Infallible => AllocPref::Infallible,
        _ => AllocPref::CodecDefault,
    }
}

// ══════════════════════════════════════════════════════════════════════
// Capabilities and descriptors
// ══════════════════════════════════════════════════════════════════════

static SVG_DECODE_CAPS: DecodeCapabilities = DecodeCapabilities::new()
    .with_incremental(true)
    .with_cheap_probe(true)
    .with_native_alpha(true)
    .with_stop(true) // polled before parsing and before drawing; resvg draws without polling
    .with_enforces_max_pixels(true)
    .with_enforces_max_memory(true)
    .with_enforces_max_input_bytes(true)
    .with_inventory(cfg!(feature = "inventory"));

static SVG_DECODE_DESCRIPTORS: &[PixelFormat] = &[PixelFormat::RGBA8_SRGB];

// ══════════════════════════════════════════════════════════════════════
// SvgDecoderConfig
// ══════════════════════════════════════════════════════════════════════

/// Decoding configuration for SVG/SVGZ format.
///
/// Renders SVGs to RGBA8 sRGB pixels using resvg. SVG-specific settings
/// (DPI, scale, background, fonts) are accessible via builder methods or
/// through [`extensions_mut()`](zencodec::decode::DecodeJob::extensions_mut)
/// on the job, which returns `&mut SvgDecoderConfig`.
#[derive(Clone, Debug)]
pub struct SvgDecoderConfig {
    render_options: RenderOptions,
}

impl Default for SvgDecoderConfig {
    fn default() -> Self {
        Self::new()
    }
}

impl SvgDecoderConfig {
    /// Create a new SVG decoder config with default settings.
    pub fn new() -> Self {
        Self {
            render_options: RenderOptions::default(),
        }
    }

    /// Set the DPI for SVG unit conversion.
    pub fn with_dpi(mut self, dpi: f32) -> Self {
        self.render_options.dpi = dpi;
        self
    }

    /// Set a uniform scale factor.
    pub fn with_scale(mut self, scale: f32) -> Self {
        self.render_options.scale = scale;
        self
    }

    /// Set the background color as \[R, G, B, A\].
    pub fn with_background(mut self, bg: [u8; 4]) -> Self {
        self.render_options.background = Some(bg);
        self
    }

    /// Set the target render width.
    pub fn with_width(mut self, width: u32) -> Self {
        self.render_options.width = Some(width);
        self
    }

    /// Set the target render height.
    pub fn with_height(mut self, height: u32) -> Self {
        self.render_options.height = Some(height);
        self
    }

    /// Set the fit mode for target dimensions.
    pub fn with_fit(mut self, fit: FitMode) -> Self {
        self.render_options.fit = fit;
        self
    }

    /// Access the underlying render options for advanced configuration.
    pub fn render_options(&self) -> &RenderOptions {
        &self.render_options
    }

    /// Mutably access the underlying render options for advanced configuration.
    pub fn render_options_mut(&mut self) -> &mut RenderOptions {
        &mut self.render_options
    }
}

impl zencodec::decode::DecoderConfig for SvgDecoderConfig {
    type Error = At<CodecError>;
    type Job<'a> = SvgDecodeJob;

    fn formats() -> &'static [ImageFormat] {
        static FORMATS: std::sync::LazyLock<Vec<ImageFormat>> =
            std::sync::LazyLock::new(|| vec![ImageFormat::Custom(&SVG_FORMAT_DEFINITION)]);
        &FORMATS
    }

    fn supported_pixel_formats() -> &'static [PixelFormat] {
        SVG_DECODE_DESCRIPTORS
    }

    fn capabilities() -> &'static DecodeCapabilities {
        &SVG_DECODE_CAPS
    }

    /// Conservative, uncalibrated render estimate.
    ///
    /// SVG rendering peak memory is genuinely hard to characterize from the
    /// output dimensions alone: resvg parses the document into a `usvg` tree and
    /// builds a `tiny-skia` render context whose size depends on the *content*
    /// (path count, gradients, filters, embedded rasters), not just the output
    /// width × height. The output buffer is a firm lower bound — the final
    /// `tiny-skia::Pixmap` is exactly W × H × 4 (RGBA8). On top of that, this
    /// estimate budgets a generous working-set multiple for the parsed tree and
    /// render scratch, and reports a wide `peak_max`. Rendering is
    /// single-threaded. Treat the numbers as a structural floor, not a measured
    /// model.
    fn estimate_decode_resources(
        &self,
        image: &zencodec::estimate::ImageCharacteristics,
        compute: &zencodec::estimate::ComputeEnvironment,
    ) -> zencodec::estimate::ResourceEstimate {
        use zencodec::estimate::{ResourceEstimate, ThreadingInformation};
        // Output raster: W * H * 4 (always RGBA8 sRGB).
        let output = image.pixels().saturating_mul(4);
        // Parsed usvg tree + tiny-skia render context: content-dependent and
        // unbounded by dimensions; budget ~3× the output raster plus a fixed
        // overhead as a structural typical.
        let fixed = 16u64 << 20;
        let typ = output.saturating_mul(4).saturating_add(fixed);
        // ~30 Mpix/s rough — vector rasterization is far slower per output
        // pixel than a block decode and varies wildly with path complexity.
        let time_ms = (image.pixels() as f64 / 30_000.0) as u64;
        ResourceEstimate::new(typ, time_ms)
            .with_peak_memory_bytes_max(output.saturating_mul(8).saturating_add(fixed))
            .with_threading(ThreadingInformation::SERIAL)
            .at_cores(compute.cores())
    }

    fn job<'a>(self) -> Self::Job<'a> {
        SvgDecodeJob {
            config: self,
            limits: ResourceLimits::none(),
            pulse: SharedPulse::default(),
        }
    }
}

// ══════════════════════════════════════════════════════════════════════
// SvgDecodeJob
// ══════════════════════════════════════════════════════════════════════

/// Per-operation SVG decode job.
pub struct SvgDecodeJob {
    config: SvgDecoderConfig,
    limits: ResourceLimits,
    pulse: SharedPulse,
}

impl SvgDecodeJob {
    /// Poll the job's pulse, returning `Err(SvgError::Stopped)` with its reason.
    fn check_stop(&self) -> crate::error::Result<()> {
        self.pulse.check().map_err(|r| at!(SvgError::from(r)))
    }

    /// Check input size against resource limits.
    fn check_input_size(&self, len: usize) -> crate::error::Result<()> {
        self.limits
            .check_input_size(len as u64)
            .map_err(|e| at!(SvgError::from(e)))
    }

    /// Build an `ImageInfo` from dimensions.
    fn build_image_info(&self, w: u32, h: u32) -> ImageInfo {
        ImageInfo::new(w, h, svg_format())
            .with_alpha(true)
            .with_bit_depth(8)
            .with_channel_count(4)
            .with_cicp(zencodec::Cicp::SRGB)
    }
}

impl<'a> zencodec::decode::DecodeJob<'a> for SvgDecodeJob {
    type Error = At<CodecError>;
    type Dec = SvgDecoder<'a>;
    type StreamDec = zencodec::decode::Unsupported<At<CodecError>>;
    type AnimationFrameDec = zencodec::decode::Unsupported<At<CodecError>>;

    fn with_pulse(mut self, pulse: SharedPulse) -> Self {
        self.pulse = pulse;
        self
    }

    fn with_limits(mut self, limits: ResourceLimits) -> Self {
        // Map zencodec limits into render options so the render path enforces them too
        let opts = &mut self.config.render_options;
        if let Some(max_w) = limits.max_width {
            opts.max_width = Some(max_w);
        }
        if let Some(max_h) = limits.max_height {
            opts.max_height = Some(max_h);
        }
        if let Some(max_px) = limits.max_pixels {
            opts.max_pixels = Some(max_px);
        }
        self.limits = limits;
        self
    }

    fn probe(&self, data: &[u8]) -> Result<ImageInfo, At<CodecError>> {
        self.check_input_size(data.len()).map_err(CodecError::of)?;
        if !crate::format::detect_svg(data) {
            return Err(SvgError::NotSvg.into());
        }

        let (w, h) = crate::render::svg_dimensions_with_memory_limit(
            data,
            &self.config.render_options,
            self.limits.max_memory_bytes,
        )
        .map_err(CodecError::of)?;
        Ok(self.build_image_info(w, h))
    }

    fn probe_full(&self, data: &[u8]) -> Result<ImageInfo, At<CodecError>> {
        self.check_input_size(data.len()).map_err(CodecError::of)?;
        // Full parse: validate the entire SVG tree, not just header detection.
        let tree = crate::render::parse_svg_with_memory_limit(
            data,
            &self.config.render_options,
            self.limits.max_memory_bytes,
        )
        .map_err(CodecError::of)?;
        let size = tree.size();
        let scale = self.config.render_options.scale;
        let w = (size.width() * scale).ceil() as u32;
        let h = (size.height() * scale).ceil() as u32;
        if w == 0 || h == 0 {
            // Same reasoning as `svg_dimensions`: usvg guarantees `tree.size()`
            // is positive on success, so zero here traces to the caller's
            // `scale`, not the image's content.
            return Err(SvgError::ZeroOutputDimensions.into());
        }
        Ok(self.build_image_info(w, h))
    }

    /// Structural inventory: every element, attribute usvg ignores, comment,
    /// processing instruction, DOCTYPE item and text run, or the gzip
    /// framing of an SVGZ file, with what the render path does with it (see
    /// `crate::inventory`). Honors `max_input_bytes` and the job's pulse; a
    /// document the decoder refuses before drawing (usvg's parse, output
    /// size, limits) draws nothing.
    #[cfg(feature = "inventory")]
    fn inventory(&self, data: &[u8]) -> Result<zencodec::inventory::Inventory, At<CodecError>> {
        use whereat::ErrorAtExt;
        self.check_input_size(data.len()).map_err(CodecError::of)?;
        let stop: &dyn Stop = &self.pulse;
        // The decoder's own checks before drawing, its render options and
        // the fonts it would load decide what is drawn.
        let options = &self.config.render_options;
        let fonts = crate::inventory::FontLookup::new(options);
        let job = crate::inventory::Job {
            stop,
            options,
            fonts: &fonts,
            max_memory_bytes: self.limits.max_memory_bytes,
        };
        match crate::inventory::svg_inventory(data, svg_format(), &job) {
            Ok(inv) => Ok(inv),
            Err(crate::inventory::InvError::Stopped(r)) => Err(SvgError::Stopped(r).into()),
            Err(crate::inventory::InvError::Parts(e)) => Err(CodecError::from_parts(
                Some("zensvg"),
                zencodec::errors::CategorizedError::category(&e),
                Box::new(e),
            )
            .start_at()),
        }
    }

    fn output_info(&self, data: &[u8]) -> Result<OutputInfo, At<CodecError>> {
        self.check_input_size(data.len()).map_err(CodecError::of)?;
        let (w, h) = crate::render::svg_dimensions_with_memory_limit(
            data,
            &self.config.render_options,
            self.limits.max_memory_bytes,
        )
        .map_err(CodecError::of)?;
        Ok(OutputInfo::full_decode(w, h, PixelFormat::RGBA8_SRGB).with_alpha(true))
    }

    fn extensions(&self) -> Option<&dyn core::any::Any> {
        Some(&self.config)
    }

    fn extensions_mut(&mut self) -> Option<&mut dyn core::any::Any> {
        Some(&mut self.config)
    }

    fn decoder(
        self,
        data: Cow<'a, [u8]>,
        _preferred: &[PixelFormat],
    ) -> Result<SvgDecoder<'a>, At<CodecError>> {
        self.check_input_size(data.len()).map_err(CodecError::of)?;
        self.check_stop().map_err(CodecError::of)?;

        // Lower the zencodec 3-mode allocation preference onto the crate-internal
        // decoder. zensvg's raster is allocated inside tiny-skia (a transitive
        // allocation this crate does not own), so the preference has no
        // zensvg-owned site to govern today; it is threaded here for boundary
        // parity with the sibling codecs and so a future crate-owned buffer can
        // honor it. The direct (non-zencodec) render API never sets it →
        // `CodecDefault`, behavior unchanged.
        let alloc_pref = alloc_pref_from_zencodec(self.limits.prefer_fallible_allocations);

        Ok(SvgDecoder {
            config: self.config,
            data,
            pulse: self.pulse,
            alloc_pref,
            max_memory_bytes: self.limits.max_memory_bytes,
        })
    }

    fn wrap_sink_error(e: zencodec::decode::SinkError) -> Self::Error {
        wrap_sink_error(e)
    }

    fn streaming_decoder(
        self,
        _data: Cow<'a, [u8]>,
        _preferred: &[PixelFormat],
    ) -> Result<zencodec::decode::Unsupported<At<CodecError>>, At<CodecError>> {
        Err(SvgError::Unsupported(zencodec::UnsupportedOperation::RowLevelDecode).into())
    }

    fn animation_frame_decoder(
        self,
        _data: Cow<'a, [u8]>,
        _preferred: &[PixelFormat],
    ) -> Result<zencodec::decode::Unsupported<At<CodecError>>, At<CodecError>> {
        Err(SvgError::Unsupported(zencodec::UnsupportedOperation::AnimationDecode).into())
    }

    /// Incremental (sans-I/O) decode: the header is reported as soon as it
    /// probes, and the image decodes through `push_decoder` once the whole
    /// file is offered. An SVG document parses as a whole before it renders.
    fn dyn_incremental_decoder(
        self,
        preferred: &[PixelFormat],
    ) -> Result<Box<zencodec::decode::DynIncrementalDecoder>, zencodec::decode::BoxedError> {
        Ok(zencodec::decode::erase_incremental(
            zencodec::helpers::WholeFileIncremental::new(self, preferred),
        ))
    }
}

fn wrap_sink_error(e: SinkError) -> At<CodecError> {
    SvgError::Sink(e.to_string()).into()
}

// ══════════════════════════════════════════════════════════════════════
// SvgDecoder
// ══════════════════════════════════════════════════════════════════════

/// Single-image SVG decoder (renderer).
pub struct SvgDecoder<'a> {
    config: SvgDecoderConfig,
    data: Cow<'a, [u8]>,
    /// The job's pulse, polled when the render starts and again once the
    /// document is parsed, before it is drawn.
    pulse: SharedPulse,
    /// Lowered allocation preference. zensvg performs no width × height-sized
    /// Rust allocation of its own in the render path (the raster is
    /// tiny-skia-owned), so this is currently a no-op carried for boundary
    /// parity; see [`crate::alloc_util`].
    alloc_pref: AllocPref,
    max_memory_bytes: Option<u64>,
}

impl zencodec::decode::Decode for SvgDecoder<'_> {
    type Error = At<CodecError>;

    fn decode(self) -> Result<DecodeOutput, At<CodecError>> {
        // Poll before the expensive parse and draw. `enough::StopReason` does not
        // implement `core::error::Error` (see `SvgError::Stopped`'s docs), so
        // `?` can't convert it directly to `At<CodecError>` in one hop — route
        // it through `SvgError` first.
        self.pulse.check().map_err(SvgError::from)?;

        // The output raster is allocated inside tiny-skia (`Pixmap::new`) below,
        // which this crate cannot route through a `try_reserve`, so the lowered
        // allocation preference has no zensvg-owned site to apply to. Bind it
        // explicitly to document that the plumbing is intentionally a no-op here.
        let _ = self.alloc_pref;

        // `render::render`'s two steps, with a poll between parsing and drawing.
        let tree = crate::render::parse_svg_with_memory_limit(
            &self.data,
            &self.config.render_options,
            self.max_memory_bytes,
        )
        .map_err(CodecError::of)?;
        self.pulse.check().map_err(SvgError::from)?;
        let result = crate::render::render_tree_with_memory_limit(
            &tree,
            &self.config.render_options,
            self.max_memory_bytes,
        )
        .map_err(CodecError::of)?;

        let pixels = PixelBuf::from_bytes(
            result.data,
            result.width,
            result.height,
            PixelFormat::RGBA8_SRGB,
        )
        .map_err(|e| SvgError::PixelBufferMismatch(format!("{e}")))?;

        let info = ImageInfo::new(result.width, result.height, svg_format())
            .with_alpha(true)
            .with_bit_depth(8)
            .with_channel_count(4)
            .with_cicp(zencodec::Cicp::SRGB);

        Ok(DecodeOutput::new(pixels, info))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zencodec::decode::{Decode, DecodeJob, DecoderConfig};
    use zencodec::resources::AllocPreference;

    const SIMPLE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="30">
        <rect width="40" height="30" fill="red"/>
        <circle cx="20" cy="15" r="10" fill="blue"/>
    </svg>"#;

    fn render_bytes_under(pref: AllocPreference) -> Vec<u8> {
        let limits = ResourceLimits::none().with_prefer_fallible_allocations(pref);
        let out = SvgDecoderConfig::new()
            .job()
            .with_limits(limits)
            .decoder(Cow::Borrowed(SIMPLE_SVG), &[])
            .expect("decoder construction succeeds")
            .decode()
            .expect("render succeeds");
        out.pixels().to_contiguous_bytes().unwrap().into_owned()
    }

    /// Rendering the same SVG under all three allocation modes must produce
    /// byte-identical output. zensvg's raster is tiny-skia-owned, so the
    /// preference is a no-op for the pixels, but this proves the boundary
    /// plumbing never perturbs the output (and exercises a real render path,
    /// unlike zenjp2 which lacks an in-tree fixture).
    #[test]
    fn alloc_pref_modes_render_byte_identical() {
        let default = render_bytes_under(AllocPreference::CodecDefault);
        let fallible = render_bytes_under(AllocPreference::Fallible);
        let infallible = render_bytes_under(AllocPreference::Infallible);
        assert!(!default.is_empty());
        assert_eq!(default.len(), 40 * 30 * 4);
        assert_eq!(default, fallible);
        assert_eq!(default, infallible);
    }

    /// The lowered preference reaches the decoder in each mode.
    #[test]
    fn alloc_pref_boundary_lowers_in_all_modes() {
        for (pref, expected) in [
            (AllocPreference::CodecDefault, AllocPref::CodecDefault),
            (AllocPreference::Fallible, AllocPref::Fallible),
            (AllocPreference::Infallible, AllocPref::Infallible),
        ] {
            let limits = ResourceLimits::none().with_prefer_fallible_allocations(pref);
            let dec = SvgDecoderConfig::new()
                .job()
                .with_limits(limits)
                .decoder(Cow::Borrowed(SIMPLE_SVG), &[])
                .expect("decoder construction succeeds");
            assert_eq!(dec.alloc_pref, expected);
        }
    }

    #[test]
    fn estimate_decode_resources_scales_with_output() {
        use zencodec::estimate::{ComputeEnvironment, ImageCharacteristics, ThreadingInformation};
        let img = ImageCharacteristics::new(800, 600, PixelFormat::RGBA8_SRGB);
        let env = ComputeEnvironment::conservative().with_cores(8);
        let est = SvgDecoderConfig::new().estimate_decode_resources(&img, &env);
        let output = 800u64 * 600 * 4;
        // Peak holds at least the output raster.
        assert!(est.peak_memory_bytes_est().unwrap() >= output);
        assert!(est.peak_memory_bytes_max().unwrap() >= est.peak_memory_bytes_est().unwrap());
        assert!(est.wall_ms().is_some());
        assert_eq!(est.threading(), Some(ThreadingInformation::SERIAL));
    }

    #[test]
    fn whereat_trace_preserved_across_codec_boundary() {
        let err = SvgDecoderConfig::new()
            .job()
            .probe(b"<svg><broken")
            .unwrap_err();
        assert!(err.frame_count() >= 1);
        assert_eq!(err.error().codec(), Some("zensvg"));
    }
}
