//! A `<BitmapFill>` of an XFL drawn shape: the library picture it names, its placement (the
//! matrix over 20 for the linear part, the translation in pixels) and whether it repeats.

#![allow(clippy::expect_used)]

use std::collections::HashMap;

use flare_core::Rgba8;
use flare_document::{BitmapFill, Content, Document, Shape};
use flare_import::{FileSource, Severity, import_xfl};

struct Files(HashMap<String, Vec<u8>>);

impl FileSource for Files {
    fn read(&self, name: &str) -> std::io::Result<Option<Vec<u8>>> {
        Ok(self.0.get(name).cloned())
    }
}

/// A `width` by `height` PNG of one colour.
fn png(width: u32, height: u32, color: [u8; 3]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("header");
    let data: Vec<u8> = (0..width * height).flat_map(|_| color).collect();
    writer.write_image_data(&data).expect("data");
    writer.finish().expect("finish");
    out
}

/// A 40 by 30 stage with one rectangle over all of it, filled with `fill`, and a library item
/// `photo.png` (a 4 by 3 red picture) unless `library` is empty.
fn stage_with(fill: &str) -> Files {
    let xml = format!(
        r##"<DOMDocument frameRate="12" width="40" height="30" backgroundColor="#FFFFFF">
<media><DOMBitmapItem name="photo.png" href="photo.png" allowSmoothing="true"/></media>
<timelines><DOMTimeline name="Scene 1"><layers><DOMLayer name="L"><frames><DOMFrame index="0"><elements>
<DOMShape><fills><FillStyle index="1">{fill}</FillStyle></fills>
<edges><Edge fillStyle1="1" edges="!0 0|800 0|800 600|0 600|0 0"/></edges></DOMShape>
</elements></DOMFrame></frames></DOMLayer></layers></DOMTimeline></timelines></DOMDocument>"##
    );
    Files(HashMap::from([
        ("DOMDocument.xml".to_owned(), xml.into_bytes()),
        ("LIBRARY/photo.png".to_owned(), png(4, 3, [255, 0, 0])),
    ]))
}

fn first_shape(document: &Document) -> Shape {
    let layer = &document.scenes()[0].timeline().layers()[0];
    layer
        .spans()
        .iter()
        .flat_map(|span| span.elements())
        .find_map(|content| match content {
            Content::Shape(shape) => Some(shape.clone()),
            _ => None,
        })
        .expect("a shape")
}

fn messages(imported: &flare_import::Imported, severity: Severity) -> String {
    imported
        .diagnostics
        .iter()
        .filter(|d| d.severity == severity)
        .map(|d| d.message.clone())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn a_bitmap_fill_of_a_library_picture_is_imported_with_its_placement() {
    let fill = r#"<BitmapFill bitmapPath="photo.png"><matrix><Matrix a="40" d="40" tx="5" ty="7"/></matrix></BitmapFill>"#;
    let imported = import_xfl(&stage_with(fill)).expect("import");
    let shape = first_shape(&imported.document);
    let bitmap: BitmapFill = shape.bitmap_fill().expect("a bitmap fill");
    let picture = imported.document.bitmaps()[0].id();
    assert_eq!(bitmap.bitmap(), picture, "the library picture it names");
    assert!(bitmap.tiled(), "a fill not clipped to its shape repeats");
    let [a, b, c, d, e, f] = bitmap.transform().as_affine().to_cols_array();
    // A matrix of 40 is two pixels a bitmap pixel (20 is one); the translation is in pixels.
    assert_eq!((a, b, c, d, e, f), (2.0, 0.0, 0.0, 2.0, 5.0, 7.0));
    assert!(messages(&imported, Severity::Unsupported).is_empty());
}

#[test]
fn a_clipped_bitmap_fill_is_shown_once_and_a_fill_naming_no_library_picture_is_reported() {
    let clipped = r#"<BitmapFill bitmapPath="photo.png" bitmapIsClipped="true"><matrix><Matrix a="20" d="20"/></matrix></BitmapFill>"#;
    let imported = import_xfl(&stage_with(clipped)).expect("import");
    let bitmap = first_shape(&imported.document)
        .bitmap_fill()
        .expect("a bitmap fill");
    assert!(!bitmap.tiled(), "clipped shows the picture once");

    let missing = r#"<BitmapFill bitmapPath="other.png"/>"#;
    let imported = import_xfl(&stage_with(missing)).expect("import");
    // As before, a fill that cannot be read leaves its shape out, and says so.
    let layer = &imported.document.scenes()[0].timeline().layers()[0];
    let painted = layer
        .spans()
        .iter()
        .flat_map(|span| span.elements())
        .any(|content| matches!(content, Content::Shape(_)));
    assert!(!painted, "no shape is drawn from it");
    let reported = messages(&imported, Severity::Unsupported);
    assert!(
        reported.contains("not an imported library bitmap"),
        "{reported}"
    );
    assert!(
        reported.contains("bitmap fills are not imported"),
        "{reported}"
    );
}

#[test]
fn the_picture_is_painted_where_the_shape_is_and_its_flat_colour_is_not_shown() {
    let fill = r#"<BitmapFill bitmapPath="photo.png"><matrix><Matrix a="20" d="20"/></matrix></BitmapFill>"#;
    let imported = import_xfl(&stage_with(fill)).expect("import");
    let document = &imported.document;
    let scene = document.scenes()[0].id();
    let evaluated = flare_eval::evaluate_frame(document, scene, 0).expect("eval");
    let stage = document.stage();
    let image = flare_render::render(
        &evaluated,
        stage.width(),
        stage.height(),
        stage.background(),
    )
    .expect("render");
    let pixel = image.pixel(10, 10).expect("pixel");
    assert_eq!(
        pixel,
        Rgba8::opaque(255, 0, 0),
        "the red picture, not the grey flat colour"
    );
}
