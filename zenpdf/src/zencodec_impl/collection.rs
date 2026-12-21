use alloc::vec::Vec;
use hayro::hayro_syntax::Pdf;
use whereat::At;
use zencodec::{
    ImageFormat, LimitExceeded, ResourceLimits, SharedPulse,
    collection::{
        Cause, Collection, CollectionError, CollectionFactory, CollectionOpenContext,
        CollectionOpenError, Composition, ErasedCollection, ImageDescription, ImageId,
        ImageRequest, Origin, RegionRequest, SelectionError,
    },
    decode::DecodePolicy,
    image::{ImageGeometry, ImageInterpretation, ImageOutput},
    source::DynReadAt,
};
use zenpixels::Orientation;

use super::{PDF_FORMATS, PdfDecoderConfig, check_pulse};
use crate::render::{self, PageSelection, PdfConfig, RenderLimits};

/// Opens PDF pages as a composited collection using the configured page bounds.
/// Opening explicitly copies resident input once into hayro's owned document.
/// The copy is capped at 128 MiB, or the caller's lower input limit.
#[non_exhaustive]
#[derive(Clone, Debug, Default)]
pub struct PdfCollectionFactory {
    decoder: PdfDecoderConfig,
}

impl PdfCollectionFactory {
    /// Create a factory with the desired sizing, background and annotation mode.
    pub fn new(decoder: PdfDecoderConfig) -> Self {
        Self { decoder }
    }
}

impl CollectionFactory for PdfCollectionFactory {
    fn formats(&self) -> &[ImageFormat] {
        &PDF_FORMATS
    }

    fn open_with<'a>(
        &self,
        source: &'a mut dyn DynReadAt,
        context: CollectionOpenContext,
    ) -> Result<ErasedCollection<'a>, Cause> {
        if context.view != Composition::Composited {
            return Err(SelectionError::UnsupportedComposition.into());
        }
        if context.output_storage.is_some() {
            return Err(CollectionOpenError::UnsupportedOutputStorage.into());
        }
        if let Some(policy) = context
            .policy
            .filter(|policy| *policy != DecodePolicy::none())
        {
            return Err(CollectionOpenError::UnsupportedDecodePolicy {
                unsupported: policy,
            }
            .into());
        }
        let requested = context.limits.unwrap_or_default();
        let mut unsupported = requested;
        unsupported.max_input_bytes = None;
        unsupported.max_width = None;
        unsupported.max_height = None;
        unsupported.max_pixels = None;
        unsupported.max_total_pixels = None;
        unsupported.max_output_bytes = None;
        if unsupported != ResourceLimits::default() {
            return Err(CollectionOpenError::UnsupportedLimits { unsupported }.into());
        }
        let pulse = context.pulse;
        check_pulse(&pulse)?;
        let data = DynReadAt::as_slice(source).ok_or(CollectionOpenError::ResidentInputRequired)?;
        let max = requested.max_input_bytes.unwrap_or(u64::MAX).min(128 << 20);
        if data.len() as u64 > max {
            return Err(At::wrap(LimitExceeded::InputSize {
                actual: data.len() as u64,
                max,
            })
            .into());
        }
        let mut input = Vec::new();
        input.try_reserve_exact(data.len()).map_err(At::wrap)?;
        for chunk in data.chunks(1 << 20) {
            check_pulse(&pulse)?;
            input.extend_from_slice(chunk);
        }
        let pdf = render::open_pdf_owned(input).map_err(zencodec::CodecError::of)?;
        let mut limits = RenderLimits::default();
        if let Some(max) = requested.max_pixels {
            limits.max_pixels_per_page = limits.max_pixels_per_page.min(max);
        }
        if pdf.pages().len() > limits.max_pages {
            return Err(SelectionError::DiscoveryLimit.into());
        }
        let mut sizes = Vec::with_capacity(pdf.pages().len());
        let mut total = 0u64;
        for (index, page) in pdf.pages().iter().enumerate() {
            check_pulse(&pulse)?;
            let (width, height) = render::raster_dimensions(
                &self.decoder.bounds,
                page.render_dimensions(),
                index as u32,
                limits.max_pixels_per_page,
            )
            .map_err(zencodec::CodecError::of)?;
            if let Some(max) = requested.max_width.filter(|&max| width > max) {
                return Err(At::wrap(LimitExceeded::Width { actual: width, max }).into());
            }
            if let Some(max) = requested.max_height.filter(|&max| height > max) {
                return Err(At::wrap(LimitExceeded::Height {
                    actual: height,
                    max,
                })
                .into());
            }
            total += u64::from(width) * u64::from(height);
            sizes.push((width, height));
        }
        requested.check_total_pixels(total).map_err(At::wrap)?;
        check_pulse(&pulse)?;
        let config = PdfConfig {
            pages: PageSelection::All,
            bounds: self.decoder.bounds,
            background: self.decoder.background,
            render_annotations: self.decoder.render_annotations,
            limits,
        };
        Ok(ErasedCollection::new(PdfPages {
            pdf,
            sizes,
            config,
            pulse,
            origin: Origin::new(),
        }))
    }
}

struct PdfPages {
    pdf: Pdf,
    sizes: Vec<(u32, u32)>,
    config: PdfConfig,
    pulse: SharedPulse,
    origin: Origin,
}

type Selection<T> = Result<T, At<CollectionError>>;

fn located(error: impl Into<Cause>) -> At<CollectionError> {
    CollectionError::located(error.into())
}

impl PdfPages {
    fn check(&self) -> Selection<()> {
        check_pulse(&self.pulse).map_err(located)
    }

    fn page(&self, id: &ImageId) -> Selection<u32> {
        self.check()?;
        self.origin.key(id).map(|key| key as u32).map_err(located)
    }
}

impl Collection for PdfPages {
    type Cursor = core::ops::Range<u32>;

    fn view(&self) -> Composition {
        Composition::Composited
    }

    fn images(&mut self) -> Selection<Self::Cursor> {
        self.check()?;
        Ok(0..self.sizes.len() as u32)
    }

    fn children(&mut self, image: &ImageId) -> Selection<Self::Cursor> {
        self.page(image)?;
        Ok(0..0)
    }

    fn next(&mut self, cursor: &mut Self::Cursor) -> Selection<Option<ImageId>> {
        self.check()?;
        Ok(cursor.next().map(|page| self.origin.image(u64::from(page))))
    }

    fn describe(&mut self, image: &ImageId) -> Selection<ImageDescription> {
        let size = self.sizes[self.page(image)? as usize];
        let description = ImageDescription::new(size).with_orientation(Orientation::Identity);
        description.validate()?;
        Ok(description)
    }

    fn decode(&mut self, image: &ImageId, request: &ImageRequest) -> Selection<ImageOutput> {
        let page = self.page(image)?;
        let (width, height) = self.sizes[page as usize];
        let region = request.region.resolve(width, height).map_err(located)?;
        if !matches!(request.region, RegionRequest::Full) {
            return Err(located(SelectionError::UnsupportedRegion));
        }
        let cfg = PdfConfig {
            pages: PageSelection::Single(page),
            ..self.config.clone()
        };
        let mut output = render::render_pages_inner(&self.pdf, &cfg)
            .map_err(zencodec::CodecError::of)
            .map_err(located)?;
        self.check()?;
        let geometry = ImageGeometry {
            canvas_width: width,
            canvas_height: height,
            region,
        };
        let mut interp = ImageInterpretation::packed(geometry, Orientation::Identity);
        interp.composition = Some(Composition::Composited);
        ImageOutput::packed(output.remove(0).buffer, Vec::new(), interp).map_err(located)
    }
}
