//! Library pictures in a SWF: each becomes a `DefineBitsLossless2` (premultiplied ARGB, zlib),
//! defined once, and a rectangle shape filled with it, which is what a SWF places. The pictures
//! Freeze Effects for Export makes reach a SWF this way.

use std::io::Write;

use flare_document::Bitmap;
use swf::{
    BitmapFormat, CharacterId, DefineBitsLossless, FillStyle, Fixed16, Matrix, Point, Rectangle,
    ShapeFlag, ShapeRecord, ShapeStyles, StyleChangeData, Tag, Twips,
};

/// `bitmap`'s pixels as a SWF stores them: premultiplied ARGB, compressed with zlib. `None` when
/// the picture is wider or taller than a SWF can say.
fn encoded(bitmap: &Bitmap) -> Option<(u16, u16, Vec<u8>)> {
    let width = u16::try_from(bitmap.width()).ok()?;
    let height = u16::try_from(bitmap.height()).ok()?;
    let (pixels, _) = bitmap.pixels().as_chunks::<4>();
    let mut argb = Vec::with_capacity(pixels.len() * 4);
    for &[r, g, b, a] in pixels {
        let times = |c: u8| ((u16::from(c) * u16::from(a) + 127) / 255) as u8;
        argb.extend_from_slice(&[a, times(r), times(g), times(b)]);
    }
    let mut zipped = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    zipped.write_all(&argb).ok()?;
    Some((width, height, zipped.finish().ok()?))
}

/// The tags that define `bitmap` as character `picture` and a shape `shape` showing it with its
/// top-left corner at the origin, one pixel to a stage unit. `None` when it cannot be written.
pub(crate) fn define(
    bitmap: &Bitmap,
    picture: CharacterId,
    shape: CharacterId,
) -> Option<[Tag<'static>; 2]> {
    let (width, height, data) = encoded(bitmap)?;
    let per_pixel = Twips::TWIPS_PER_PIXEL;
    let (w, h) = (i32::from(width) * per_pixel, i32::from(height) * per_pixel);
    let bounds = Rectangle {
        x_min: Twips::ZERO,
        x_max: Twips::new(w),
        y_min: Twips::ZERO,
        y_max: Twips::new(h),
    };
    let fill = FillStyle::Bitmap {
        id: picture,
        // A bitmap fill is laid in twips: twenty to a pixel.
        matrix: Matrix {
            a: Fixed16::from_f64(f64::from(per_pixel)),
            d: Fixed16::from_f64(f64::from(per_pixel)),
            ..Matrix::IDENTITY
        },
        is_smoothed: true,
        is_repeating: false,
    };
    let edge = |dx: i32, dy: i32| ShapeRecord::StraightEdge {
        delta: swf::PointDelta {
            dx: Twips::new(dx),
            dy: Twips::new(dy),
        },
    };
    let records = vec![
        ShapeRecord::StyleChange(Box::new(StyleChangeData {
            move_to: Some(Point {
                x: Twips::ZERO,
                y: Twips::ZERO,
            }),
            fill_style_0: None,
            fill_style_1: Some(1),
            line_style: None,
            new_styles: None,
        })),
        edge(w, 0),
        edge(0, h),
        edge(-w, 0),
        edge(0, -h),
    ];
    Some([
        Tag::DefineBitsLossless(DefineBitsLossless {
            version: 2,
            id: picture,
            format: BitmapFormat::Rgb32,
            width,
            height,
            data: data.into(),
        }),
        Tag::DefineShape(Box::new(swf::Shape {
            version: 4,
            id: shape,
            shape_bounds: bounds,
            edge_bounds: bounds,
            flags: ShapeFlag::NON_ZERO_WINDING_RULE,
            styles: ShapeStyles {
                fill_styles: vec![fill],
                line_styles: Vec::new(),
            },
            shape: records,
        })),
    ])
}
