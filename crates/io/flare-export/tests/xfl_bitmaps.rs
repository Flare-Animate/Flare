//! Library bitmaps in XFL export: the pixels go out as a lossless PNG under `LIBRARY/`, a bitmap
//! instance and a bitmap fill name the item, and the import of what was written reads the same
//! pixels and placements back (the round trip uses `flare-import`'s own reader).
#![allow(clippy::expect_used)]

use std::collections::HashMap;
use std::num::NonZeroU32;

use flare_core::{
    BitmapId, DocumentId, FrameRate, InstanceId, LayerId, Rgba8, SceneId, ShapeId, Transform2D,
};
use flare_document::{
    Bitmap, BitmapFill, BitmapInstance, Content, Document, FrameSpan, Layer, Scene, Shape, Timeline,
};
use flare_export::{Output, export_xfl};
use flare_import::{FileSource, import_xfl};
use glamx::DAffine2;

/// A 2 by 2 bitmap whose four pixels differ, so a wrong pixel order would show.
fn bitmap(id: BitmapId, name: &str) -> Bitmap {
    let rgba = vec![
        255, 0, 0, 255, 0, 255, 0, 255, //
        0, 0, 255, 255, 255, 255, 0, 128,
    ];
    Bitmap::new(id, name, 2, 2, rgba).expect("bitmap")
}

/// A 40 by 40 document: a filled square on one layer (with `fill`), and a bitmap instance on a
/// second layer (with `instance`), with the bitmaps in `bitmaps`.
fn document(
    fill: Option<BitmapFill>,
    instance: Option<BitmapInstance>,
    bitmaps: Vec<Bitmap>,
) -> Document {
    let mut square =
        Shape::rect(ShapeId::new(), 0.0, 0.0, 40.0, 40.0, Rgba8::opaque(0, 0, 0)).expect("rect");
    if let Some(fill) = fill {
        square = square.with_bitmap_fill(fill);
    }
    let mut layers = vec![
        Layer::new(
            LayerId::new(),
            "Shapes",
            vec![FrameSpan::new(0, NonZeroU32::MIN, Content::Shape(square))],
        )
        .expect("layer"),
    ];
    if let Some(instance) = instance {
        layers.push(
            Layer::new(
                LayerId::new(),
                "Pictures",
                vec![FrameSpan::new(
                    0,
                    NonZeroU32::MIN,
                    Content::Bitmap(instance),
                )],
            )
            .expect("layer"),
        );
    }
    Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![Scene::new(SceneId::new(), "S", Timeline::new(layers))],
        vec![],
    )
    .expect("document")
    .with_bitmaps(bitmaps)
    .expect("bitmaps")
}

fn translation(x: f64, y: f64) -> Transform2D {
    Transform2D::new(DAffine2::from_translation(glamx::DVec2::new(x, y))).expect("transform")
}

/// The output's files as an importer reads them: the main document and the library folder.
struct Files(HashMap<String, Vec<u8>>);

impl FileSource for Files {
    fn read(&self, name: &str) -> std::io::Result<Option<Vec<u8>>> {
        Ok(self.0.get(name).cloned())
    }
}

fn files_of(output: &Output) -> Files {
    let mut map = HashMap::new();
    for (name, body) in &output.files {
        map.insert(name.clone(), body.clone().into_bytes());
    }
    for (name, bytes) in &output.kept {
        map.insert(name.clone(), bytes.clone());
    }
    Files(map)
}

fn main_xml(output: &Output) -> &str {
    output
        .files
        .iter()
        .find(|(name, _)| name == "DOMDocument.xml")
        .map(|(_, body)| body.as_str())
        .expect("the main document")
}

#[test]
fn a_bitmap_instance_and_fill_name_the_item_its_png_is_written_and_the_import_reads_it_back() {
    let id = BitmapId::new();
    let fill = BitmapFill::new(
        id,
        Transform2D::new(DAffine2::from_cols_array(&[2.0, 0.0, 0.0, 3.0, 5.0, 6.0])).expect("t"),
        false,
        true,
    )
    .expect("fill");
    let instance = BitmapInstance::new(InstanceId::new(), id, translation(10.0, 4.0));
    let original = document(Some(fill), Some(instance), vec![bitmap(id, "Photo")]);
    let output = export_xfl(&original).expect("export");

    let xml = main_xml(&output);
    assert!(
        xml.contains(r#"<DOMBitmapItem name="Photo" href="Photo.png""#),
        "{xml}"
    );
    assert!(
        xml.contains(r#"<BitmapFill bitmapPath="Photo" bitmapIsClipped="true">"#),
        "{xml}"
    );
    assert!(
        xml.contains(r#"<DOMBitmapInstance libraryItemName="Photo">"#),
        "{xml}"
    );
    assert!(
        !output
            .diagnostics
            .iter()
            .any(|d| d.message.contains("not built yet")),
        "{:?}",
        output.diagnostics
    );
    let png = output
        .kept
        .iter()
        .find(|(name, _)| name == "LIBRARY/Photo.png")
        .map(|(_, bytes)| bytes.clone())
        .expect("the PNG is written under LIBRARY/");
    assert!(png.starts_with(&[0x89, b'P', b'N', b'G']), "a PNG");

    let imported = import_xfl(&files_of(&output)).expect("the export reads back");
    let document = &imported.document;
    assert_eq!(document.bitmaps().len(), 1, "{:?}", imported.diagnostics);
    assert_eq!(
        document.bitmaps()[0].pixels(),
        original.bitmaps()[0].pixels(),
        "the pixels are the same"
    );
    let layers = document.scenes()[0].timeline().layers();
    let Content::Shape(square) = layers[0].spans()[0].content() else {
        panic!("a shape")
    };
    let back = square.bitmap_fill().expect("the bitmap fill is kept");
    let want = [2.0, 0.0, 0.0, 3.0, 5.0, 6.0];
    let got = back.transform().as_affine().to_cols_array();
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() < 1e-6, "fill matrix {got:?} is {want:?}");
    }
    assert!(!back.tiled(), "a clipped fill stays clipped");
    let Content::Bitmap(placed) = layers[1].spans()[0].content() else {
        panic!("a bitmap instance")
    };
    let at = placed.transform().as_affine().translation;
    assert!(
        (at.x - 10.0).abs() < 1e-6 && (at.y - 4.0).abs() < 1e-6,
        "{at:?}"
    );
}

#[test]
fn two_bitmaps_with_one_name_get_two_items_and_two_files() {
    let (a, b) = (BitmapId::new(), BitmapId::new());
    let output = export_xfl(&document(
        None,
        None,
        vec![bitmap(a, "Photo"), bitmap(b, "Photo")],
    ))
    .expect("export");
    let xml = main_xml(&output);
    assert!(xml.contains(r#"name="Photo" href="Photo.png""#), "{xml}");
    assert!(
        xml.contains(r#"name="Photo 2" href="Photo 2.png""#),
        "{xml}"
    );
    let files: Vec<&str> = output.kept.iter().map(|(n, _)| n.as_str()).collect();
    assert!(
        files.contains(&"LIBRARY/Photo.png") && files.contains(&"LIBRARY/Photo 2.png"),
        "{files:?}"
    );
    assert!(
        output
            .diagnostics
            .iter()
            .any(|d| d.message.contains("renamed")),
        "{:?}",
        output.diagnostics
    );
}
