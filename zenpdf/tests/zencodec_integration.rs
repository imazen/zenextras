#![cfg(feature = "zencodec")]

use std::borrow::Cow;

use zencodec::ResourceLimits;
use zencodec::decode::{Decode, DecodeJob, DecoderConfig};
use zenpdf::{PdfDecoderConfig, RenderBounds};

fn test_pdf() -> Vec<u8> {
    std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/test.pdf"
    ))
    .expect("test PDF not found at tests/fixtures/test.pdf")
}

#[test]
fn probe() {
    let dec = PdfDecoderConfig::new();
    let info = dec.job().probe(&test_pdf()).unwrap();
    assert_eq!(info.width, 595);
    assert_eq!(info.height, 841);
    assert!(info.has_alpha);
    assert_eq!(info.frame_count(), Some(1));
}

#[test]
fn one_shot_decode() {
    let dec = PdfDecoderConfig::new();
    let output = dec
        .job()
        .decoder(Cow::Borrowed(&test_pdf()), &[])
        .unwrap()
        .decode()
        .unwrap();
    assert_eq!(output.width(), 595);
    assert_eq!(output.height(), 841);
}

#[test]
fn one_shot_with_bounds() {
    let dec = PdfDecoderConfig::new().with_bounds(RenderBounds::Dpi(144.0));
    let output = dec
        .job()
        .decoder(Cow::Borrowed(&test_pdf()), &[])
        .unwrap()
        .decode()
        .unwrap();
    assert_eq!(output.width(), 1190);
    assert_eq!(output.height(), 1683);
}

#[test]
fn start_frame_index_hint() {
    let dec = PdfDecoderConfig::new();
    let data = test_pdf();
    // Page 0 of a 1-page PDF — start_frame=0 should work.
    let output = dec
        .job()
        .with_start_frame_index(0)
        .decoder(Cow::Borrowed(&data), &[])
        .unwrap()
        .decode()
        .unwrap();
    assert_eq!(output.width(), 595);
}

#[test]
fn streaming_decode_unsupported() {
    let dec = PdfDecoderConfig::new();
    let data = test_pdf();
    let result = dec.job().streaming_decoder(Cow::Borrowed(&data), &[]);
    assert!(result.is_err());
}

#[test]
fn animation_decode_unsupported() {
    let dec = PdfDecoderConfig::new();
    let data = test_pdf();
    let result = dec.job().animation_frame_decoder(Cow::Borrowed(&data), &[]);
    assert!(result.is_err());
}

#[test]
fn output_info() {
    let dec = PdfDecoderConfig::new().with_bounds(RenderBounds::Exact {
        width: 800,
        height: 600,
    });
    let info = dec.job().output_info(&test_pdf()).unwrap();
    assert_eq!(info.width, 800);
    assert_eq!(info.height, 600);
}

// --- Resource limit tests ---

#[test]
fn limits_reject_large_output() {
    let dec = PdfDecoderConfig::new().with_bounds(RenderBounds::Dpi(300.0));
    let limits = ResourceLimits::none().with_max_pixels(100_000);
    let data = test_pdf();
    // 300 DPI on A4 ≈ 2480x3508 = ~8.7M pixels, way over 100k limit
    let result = dec
        .job()
        .with_limits(limits)
        .decoder(Cow::Borrowed(&data), &[]);
    assert!(result.is_err());
}

#[test]
fn limits_reject_large_input() {
    let dec = PdfDecoderConfig::new();
    let limits = ResourceLimits::none().with_max_input_bytes(100);
    let data = test_pdf();
    // Test PDF is >100 bytes
    let result = dec.job().with_limits(limits).probe(&data);
    assert!(result.is_err());
}

#[test]
fn limits_accept_within_bounds() {
    let dec = PdfDecoderConfig::new().with_bounds(RenderBounds::Scale(0.1));
    let limits = ResourceLimits::none().with_max_pixels(100_000);
    let data = test_pdf();
    // Scale 0.1 on A4 ≈ 59x84 = ~4.9k pixels, well within 100k
    let output = dec
        .job()
        .with_limits(limits)
        .decoder(Cow::Borrowed(&data), &[])
        .unwrap()
        .decode()
        .unwrap();
    assert!(output.width() > 0);
    assert!(output.height() > 0);
}

#[test]
fn push_decoder() {
    use std::fmt::Write as _;
    use zencodec::decode::{DecodeRowSink, SinkError};
    use zenpixels::{AlphaMode, PixelFormat, PixelViewMut};

    struct CollectSink {
        data: Vec<u8>,
        stride: usize,
        format: Option<PixelFormat>,
    }

    impl DecodeRowSink for CollectSink {
        fn begin(&mut self, width: u32, height: u32, format: PixelFormat) -> Result<(), SinkError> {
            assert_eq!((width, height), (6, 4));
            assert_eq!(format.color().alpha(), AlphaMode::Straight);
            self.format = Some(format);
            self.stride = width as usize * 4 + 7;
            self.data.resize(self.stride * height as usize, 0xA5);
            Ok(())
        }

        fn provide_next_buffer(
            &mut self,
            strip: zencodec::decode::RowStrip,
            pixel_format: &PixelFormat,
        ) -> Result<PixelViewMut<'_>, SinkError> {
            assert_eq!(self.format.as_ref(), Some(pixel_format));
            let start = strip.y as usize * self.stride;
            let end = start + strip.height as usize * self.stride;
            PixelViewMut::new(
                &mut self.data[start..end],
                strip.width,
                strip.height,
                self.stride,
                pixel_format.clone(),
            )
            .map_err(|e| -> SinkError { e.to_string().into() })
        }
    }

    let mark = "1 0 0 rg\n1 1 2 1 re f";
    let mut pdf = String::from("%PDF-1.4\n");
    let mut offsets = Vec::new();
    for (index, object) in [
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 6 4] /Resources << >> /Contents 4 0 R >>"
            .into(),
        format!("<< /Length {} >>\nstream\n{mark}\nendstream", mark.len()),
    ]
    .iter()
    .enumerate()
    {
        offsets.push(pdf.len());
        writeln!(&mut pdf, "{} 0 obj\n{object}\nendobj", index + 1).unwrap();
    }
    let xref = pdf.len();
    pdf.push_str("xref\n0 5\n0000000000 65535 f \n");
    for offset in offsets {
        writeln!(&mut pdf, "{offset:010} 00000 n ").unwrap();
    }
    writeln!(
        &mut pdf,
        "trailer\n<< /Root 1 0 R /Size 5 >>\nstartxref\n{xref}\n%%EOF"
    )
    .unwrap();

    let dec = PdfDecoderConfig::new().with_background([0, 0, 255, 255]);
    let one = dec
        .clone()
        .job()
        .decoder(Cow::Borrowed(pdf.as_bytes()), &[])
        .unwrap()
        .decode()
        .unwrap();
    let mut sink = CollectSink {
        data: Vec::new(),
        stride: 0,
        format: None,
    };
    let info = dec
        .job()
        .push_decoder(Cow::Borrowed(pdf.as_bytes()), &mut sink, &[])
        .unwrap();
    assert_eq!((info.width, info.height), (6, 4));
    assert_eq!((one.width(), one.height()), (6, 4));
    assert_eq!(one.pixels().format(), sink.format.as_ref().unwrap());
    assert_eq!(sink.data.len(), 4 * sink.stride);
    for (y, row) in sink.data.chunks_exact(sink.stride).enumerate() {
        assert_eq!(&row[..24], one.pixels().row(y as u32));
        assert_eq!(&row[24..], &[0xA5; 7]);
        for (x, pixel) in row[..24].as_chunks::<4>().0.iter().enumerate() {
            // PDF uses bottom-left coordinates. x=1..3, y=1..2 maps to row 2.
            let expected = if y == 2 && (1..3).contains(&x) {
                [255, 0, 0, 255]
            } else {
                [0, 0, 255, 255]
            };
            assert_eq!(*pixel, expected, "at ({x}, {y})");
        }
    }
}

#[test]
fn capabilities_are_accurate() {
    let caps = PdfDecoderConfig::capabilities();
    assert!(caps.cheap_probe());
    assert!(caps.native_alpha());
}

#[test]
fn format_detection() {
    let detect = zenpdf::PDF_FORMAT.detect;
    assert!(detect(b"%PDF-1.7 rest of file"));
    assert!(!detect(b"not a pdf"));
    assert!(!detect(b""));
}

#[test]
fn pdf_format_aligns_with_builtin_image_format() {
    use zencodec::ImageFormat;

    assert_eq!(zenpdf::PDF_FORMAT.image_format, Some(ImageFormat::Pdf));
    assert_eq!(zenpdf::PDF_FORMAT.to_image_format(), ImageFormat::Pdf);
    assert_eq!(PdfDecoderConfig::formats(), &[ImageFormat::Pdf]);

    let dec = PdfDecoderConfig::new();
    let info = dec.clone().job().probe(&test_pdf()).unwrap();
    assert_eq!(info.format, ImageFormat::Pdf);

    let out = dec
        .job()
        .decoder(Cow::Borrowed(&test_pdf()), &[])
        .unwrap()
        .decode()
        .unwrap();
    assert_eq!(out.info().format, ImageFormat::Pdf);
}

// --- AllocPreference (3-mode) tests ---

fn render_bytes_under(pref: zencodec::resources::AllocPreference) -> Vec<u8> {
    let limits = ResourceLimits::none().with_prefer_fallible_allocations(pref);
    let out = PdfDecoderConfig::new()
        .with_bounds(RenderBounds::Scale(0.5))
        .job()
        .with_limits(limits)
        .decoder(Cow::Borrowed(&test_pdf()), &[])
        .expect("decoder construction succeeds")
        .decode()
        .expect("render succeeds");
    out.pixels().to_contiguous_bytes().unwrap().into_owned()
}

/// Rendering the same PDF page under all three allocation modes must produce
/// byte-identical output. zenpdf's raster is hayro-owned, so the preference is
/// a no-op for the pixels, but this proves the boundary plumbing never perturbs
/// the output.
#[test]
fn alloc_pref_modes_render_byte_identical() {
    let default = render_bytes_under(zencodec::resources::AllocPreference::CodecDefault);
    let fallible = render_bytes_under(zencodec::resources::AllocPreference::Fallible);
    let infallible = render_bytes_under(zencodec::resources::AllocPreference::Infallible);
    assert!(!default.is_empty());
    assert_eq!(default, fallible);
    assert_eq!(default, infallible);
}

#[test]
fn estimate_decode_resources_scales_with_output() {
    use zencodec::estimate::{ComputeEnvironment, ImageCharacteristics, ThreadingInformation};
    use zenpixels::PixelFormat;
    let img = ImageCharacteristics::new(595, 841, PixelFormat::RGBA8_SRGB);
    let env = ComputeEnvironment::conservative().with_cores(8);
    let est = PdfDecoderConfig::new().estimate_decode_resources(&img, &env);
    let output = 595u64 * 841 * 4;
    // Peak holds at least the output raster.
    assert!(est.peak_memory_bytes_est().unwrap() >= output);
    assert!(est.peak_memory_bytes_max().unwrap() >= est.peak_memory_bytes_est().unwrap());
    assert!(est.wall_ms().is_some());
    assert_eq!(est.threading(), Some(ThreadingInformation::SERIAL));
}

// --- ErrorCategory / Pattern-B envelope tests ---

/// Pattern B forcing test: drive the zenpdf decoder through the **dyn**
/// surface so its `At<CodecError>` is erased to a boxed `dyn Error`, and
/// assert a generic consumer still recovers the
/// [`ErrorCategory`](zencodec::ErrorCategory) *and* the originating codec
/// name. Under the prior Pattern A (`type Error = PdfError`, a bare native
/// enum) both would be `None` after erasure — there is no shared concrete
/// type to downcast to. This is the regression gate for the envelope.
#[test]
fn envelope_category_survives_dyn_erasure() {
    use zencodec::decode::DynDecoderConfig;
    use zencodec::errors::ImageError;
    use zencodec::{CodecError, CodecErrorExt, ErrorCategory};

    let cfg = PdfDecoderConfig::new();
    let dyn_cfg: &dyn DynDecoderConfig = &cfg;
    let erased = dyn_cfg
        .dyn_job()
        .probe(b"not a pdf")
        .expect_err("malformed input must fail to probe");

    // `open_pdf_owned` maps hayro's `LoadPdfError::Invalid` to
    // `PdfError::Malformed`, which categorizes as `Image(Malformed)`; the
    // envelope carries both that category and the codec name through erasure.
    assert_eq!(
        erased.error_category(),
        Some(ErrorCategory::Image(ImageError::Malformed))
    );
    assert_eq!(
        erased.codec_error().and_then(CodecError::codec),
        Some("zenpdf")
    );
}

/// A page-index-out-of-range failure (a caller-request fault, not an
/// image-bytes fault) categorizes as `Request(Invalid(Parameters))` via the
/// direct (non-zencodec) API — the same `PdfError` the zencodec trait
/// boundary above bridges into the envelope.
#[test]
fn page_out_of_range_is_request_fault() {
    use zencodec::ErrorCategory;
    use zencodec::errors::{CategorizedError, InvalidKind, RequestError};

    let data = test_pdf();
    // Test PDF has 1 page — page 5 is out of range.
    let err = zenpdf::page_dimensions(&data, 5).unwrap_err();
    assert!(err.frame_count() >= 1);
    assert_eq!(
        err.error().category(),
        ErrorCategory::Request(RequestError::Invalid(InvalidKind::Parameters))
    );
}
