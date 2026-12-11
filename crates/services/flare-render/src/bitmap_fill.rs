//! Bitmaps on the rasterizer: a library picture made into premultiplied pixels, and a shape
//! painted with one (a bitmap fill), tiled across it or shown once in its rectangle.

use std::sync::Arc;

use flare_core::Rgba8;
use flare_document::{Bitmap, BitmapFill, ColorTransform};
use vello_cpu::kurbo::{Affine, BezPath, Rect, Shape as _};
use vello_cpu::peniko::{Extend, ImageBrush, ImageQuality, ImageSampler};
use vello_cpu::{ImageSource, Pixmap, RenderContext};

/// The picture as premultiplied pixels for the rasterizer, with `effect` (a symbol's colour
/// effect, which works on straight colours) applied first. `None` when a side does not fit the
/// rasterizer, which a bitmap's own bounds keep from happening.
pub(crate) fn premultiplied_pixmap(
    bitmap: &Bitmap,
    effect: Option<ColorTransform>,
) -> Option<Pixmap> {
    let (w, h) = (
        u16::try_from(bitmap.width()).ok()?,
        u16::try_from(bitmap.height()).ok()?,
    );
    let mut pixmap = Pixmap::new(w, h);
    for (out, rgba) in pixmap
        .data_mut()
        .iter_mut()
        .zip(bitmap.pixels().as_chunks::<4>().0)
    {
        let rgba = match effect {
            Some(effect) => effect
                .apply(Rgba8::new(rgba[0], rgba[1], rgba[2], rgba[3]))
                .to_array(),
            None => *rgba,
        };
        let a = u16::from(rgba[3]);
        let mul = |c: u8| ((u16::from(c) * a + 127) / 255) as u8;
        out.r = mul(rgba[0]);
        out.g = mul(rgba[1]);
        out.b = mul(rgba[2]);
        out.a = rgba[3];
    }
    Some(pixmap)
}

/// Fills `path` (already in the shape's coordinates, under the context's current transform) with
/// `bitmap` as `fill` places it. Tiled, the picture repeats across the whole path; otherwise the
/// path shows the picture's own rectangle and nothing beyond it.
pub(crate) fn fill_with_bitmap(
    ctx: &mut RenderContext,
    path: &BezPath,
    fill: &BitmapFill,
    bitmap: &Bitmap,
) {
    let Some(pixmap) = premultiplied_pixmap(bitmap, None) else {
        return;
    };
    let (w, h) = (f64::from(pixmap.width()), f64::from(pixmap.height()));
    let [a, b, c, d, e, f] = fill.transform().as_affine().to_cols_array();
    let placement = Affine::new([a, b, c, d, e, f]);
    let extend = if fill.tiled() {
        Extend::Repeat
    } else {
        Extend::Pad
    };
    let quality = if fill.smooth() {
        ImageQuality::Medium
    } else {
        ImageQuality::Low
    };
    ctx.set_paint(ImageBrush {
        image: ImageSource::Pixmap(Arc::new(pixmap)),
        sampler: ImageSampler {
            x_extend: extend,
            y_extend: extend,
            quality,
            alpha: 1.0,
        },
    });
    ctx.set_paint_transform(placement);
    if fill.tiled() {
        ctx.fill_path(path);
    } else {
        let mut picture = Rect::new(0.0, 0.0, w, h).to_path(0.1);
        picture.apply_affine(placement);
        ctx.push_clip_layer(&picture);
        ctx.fill_path(path);
        ctx.pop_layer();
    }
    ctx.set_paint_transform(Affine::IDENTITY);
}
