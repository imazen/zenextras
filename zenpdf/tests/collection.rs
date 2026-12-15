#![cfg(feature = "zencodec")]

use std::io::Write;
use zencodec::{
    CodecSet, ImageFormat, LimitExceeded, ResourceLimits, SharedPulse,
    collection::{
        CollectionFactory, CollectionOpenContext, Composition, ImageRequest, OpenRequest,
    },
    operation::PolicySet,
    source::{ReadAtShim, SliceReadAt},
};
use zenpdf::{PDF_FORMAT, PdfCollectionFactory};

fn document() -> Vec<u8> {
    let mut pdf = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    let mut object = |content: &str| {
        offsets.push(pdf.len());
        writeln!(pdf, "{} 0 obj\n{content}\nendobj", offsets.len()).unwrap();
    };
    object("<< /Type /Catalog /Pages 2 0 R >>");
    object("<< /Type /Pages /K#69ds [3 0 R 4 0 R] /Count 2 >>");
    object("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 3 2] /Resources <<>> /Contents 5 0 R >>");
    object("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 2 4] /Resources <<>> /Contents 6 0 R >>");
    for content in ["1 0 0 rg 0 0 3 2 re f\n", "0 0 1 rg 0 0 2 4 re f\n"] {
        object(&format!(
            "<< /Length {} >>\nstream\n{content}endstream",
            content.len()
        ));
    }
    let xref = pdf.len();
    writeln!(pdf, "xref\n0 7\n0000000000 65535 f ").unwrap();
    for offset in offsets {
        writeln!(pdf, "{offset:010} 00000 n ").unwrap();
    }
    writeln!(
        pdf,
        "trailer\n<< /Size 7 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF"
    )
    .unwrap();
    pdf
}

#[test]
fn pages_are_independently_selectable() {
    let data = document();
    let mut source = ReadAtShim(SliceReadAt::new(&data));
    let codecs = CodecSet::new().with_collection(PdfCollectionFactory::default());
    let mut images = codecs
        .open_collection(
            ImageFormat::Custom(&PDF_FORMAT),
            &mut source,
            OpenRequest::new(Composition::Composited, 16),
            PolicySet::new(),
            SharedPulse::default(),
        )
        .unwrap();
    let mut cursor = images.images().unwrap();
    let first = images.next(&mut cursor).unwrap().unwrap();
    let second = images.next(&mut cursor).unwrap().unwrap();
    assert!(images.next(&mut cursor).unwrap().is_none());

    let out = std::env::var_os("ZENPDF_COLLECTION_ORACLE_DIR").map(std::path::PathBuf::from);
    if let Some(dir) = &out {
        std::fs::write(dir.join("pages.pdf"), &data).unwrap();
    }
    for (index, id, size, rgba) in [
        (2, second, (2, 4), [0, 0, 255, 255]),
        (1, first, (3, 2), [255, 0, 0, 255]),
    ] {
        let mut children = images.children(&id).unwrap();
        assert!(images.next(&mut children).unwrap().is_none());
        assert_eq!(images.describe(&id).unwrap().stored_size, size);
        let image = images.decode(&id, &ImageRequest::new()).unwrap();
        image
            .with_pixels(|pixels| {
                let mut rgb = Vec::new();
                for y in 0..size.1 {
                    for pixel in pixels.row(y).as_chunks::<4>().0 {
                        assert_eq!(*pixel, rgba);
                        rgb.extend_from_slice(&pixel[..3]);
                    }
                }
                if let Some(dir) = &out {
                    std::fs::write(dir.join(format!("page-{index}.rgb")), rgb).unwrap();
                }
            })
            .unwrap();
    }
}

#[test]
fn aggregate_limit_is_checked_before_rendering() {
    let data = document();
    let mut source = ReadAtShim(SliceReadAt::new(&data));
    let mut context = CollectionOpenContext::new(
        ImageFormat::Custom(&PDF_FORMAT),
        Composition::Composited,
        SharedPulse::default(),
    );
    context.limits = Some(ResourceLimits::default().with_max_total_pixels(13));
    let error = PdfCollectionFactory::default()
        .open_with(&mut source, context)
        .err()
        .unwrap();
    assert!(matches!(
        zencodec::find_cause::<LimitExceeded>(error.as_ref()),
        Some(LimitExceeded::TotalPixels {
            actual: 14,
            max: 13
        })
    ));
}
