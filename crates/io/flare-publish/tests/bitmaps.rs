//! Bitmaps in a SWF are written as lossless pictures filling a rectangle; HTML5 still refuses
//! them with a named error rather than publishing without them.
#![allow(clippy::expect_used)]

use std::io::Read;
use std::num::NonZeroU32;

use flare_core::{BitmapId, DocumentId, FrameRate, InstanceId, LayerId, SceneId, Transform2D};
use flare_document::{
    Bitmap, BitmapInstance, Content, Document, FrameSpan, Layer, Scene, Timeline,
};
use flare_publish::{Html5Options, PublishError, PublishOptions, publish_html5, publish_swf};
use glamx::{DAffine2, DVec2};

/// Two pixels: opaque red and half-clear white, placed at (10, 20) and half transparent.
fn document() -> Document {
    let pixels = vec![255, 0, 0, 255, 255, 255, 255, 128];
    let bitmap = Bitmap::new(BitmapId::new(), "b", 2, 1, pixels).expect("bitmap");
    let at = Transform2D::new(DAffine2::from_translation(DVec2::new(10.0, 20.0))).expect("at");
    let content =
        Content::Bitmap(BitmapInstance::new(InstanceId::new(), bitmap.id(), at).with_opacity(0.5));
    let span = FrameSpan::new(0, NonZeroU32::new(2).expect("nz"), content);
    let layer = Layer::new(LayerId::new(), "L", vec![span]).expect("layer");
    Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![Scene::new(SceneId::new(), "S", Timeline::new(vec![layer]))],
        vec![],
    )
    .expect("document")
    .with_bitmaps(vec![bitmap])
    .expect("bitmaps")
}

#[test]
fn swf_publish_writes_a_bitmap_once_as_premultiplied_argb_in_a_filled_rectangle() {
    let published =
        publish_swf(&document(), &PublishOptions { compress: false }).expect("published");
    let movie = swf::decompress_swf(&published.bytes[..]).expect("decompress");
    let parsed = swf::parse_swf(&movie).expect("parse");
    let pictures: Vec<_> = parsed
        .tags
        .iter()
        .filter_map(|t| match t {
            swf::Tag::DefineBitsLossless(b) => Some(b),
            _ => None,
        })
        .collect();
    assert_eq!(pictures.len(), 1, "defined once for both frames");
    let picture = pictures[0];
    assert_eq!((picture.version, picture.width, picture.height), (2, 2, 1));
    let mut argb = Vec::new();
    flate2::read::ZlibDecoder::new(&picture.data[..])
        .read_to_end(&mut argb)
        .expect("zlib");
    assert_eq!(argb, vec![255, 255, 0, 0, 128, 128, 128, 128]);
    let filled = parsed.tags.iter().any(|t| match t {
        swf::Tag::DefineShape(shape) => shape
            .styles
            .fill_styles
            .iter()
            .any(|f| matches!(f, swf::FillStyle::Bitmap { id, .. } if *id == picture.id)),
        _ => false,
    });
    assert!(filled, "a rectangle shows the picture");
    let placed = parsed.tags.iter().find_map(|t| match t {
        swf::Tag::PlaceObject(p) => Some(p),
        _ => None,
    });
    let placed = placed.expect("placed");
    let matrix = placed.matrix.expect("where");
    assert_eq!(
        (matrix.tx.get(), matrix.ty.get()),
        (200, 400),
        "at (10, 20) in twips"
    );
    let color = placed.color_transform.expect("faded");
    assert_eq!(color.a_multiply, swf::Fixed8::from_f32(0.5));
}

#[test]
fn html5_publish_still_refuses_bitmaps() {
    let error = publish_html5(&document(), &Html5Options::default()).expect_err("refused");
    assert!(matches!(
        error,
        PublishError::BitmapsUnsupported { frame: 0 }
    ));
}
