//! Where bent artwork is: the box around what a deformer made of it, so a selection box follows a
//! bent drawing instead of the shape it had before the bend.

use emath::{Pos2, Rect};
use flare_core::SymbolId;
use flare_document::{Content, Deformer, Document, FrameSpan, PathSegment, Shape};
use glamx::{DAffine2, DVec2};

use super::bounds::MAX_BOUNDS_DEPTH;

/// Points taken along each curve of an outline.
const CURVE_STEPS: usize = 8;

/// Points taken along each side of a picture.
const SIDE_STEPS: usize = 8;

/// Outline points of the artwork in a symbol's first frame, in its own space, and the widest
/// half stroke among them.
fn symbol_points(document: &Document, symbol: SymbolId, depth: usize, out: &mut Vec<DVec2>) -> f32 {
    if depth > MAX_BOUNDS_DEPTH {
        return 0.0;
    }
    let Some(found) = document.symbol(symbol) else {
        return 0.0;
    };
    let mut pad = 0.0f32;
    for layer in found.timeline().layers() {
        for element in layer.span_at(0).into_iter().flat_map(FrameSpan::elements) {
            pad = pad.max(content_points(document, element, depth, out));
        }
    }
    pad
}

/// Outline points of `content`, in the space it is placed in, and its half stroke.
pub(crate) fn content_points(
    document: &Document,
    content: &Content,
    depth: usize,
    out: &mut Vec<DVec2>,
) -> f32 {
    match content {
        Content::Shape(shape) => shape_points(shape, out),
        Content::Bitmap(placed) => {
            let Some(bitmap) = document.bitmap(placed.bitmap()) else {
                return 0.0;
            };
            let (w, h) = (f64::from(bitmap.width()), f64::from(bitmap.height()));
            let matrix = placed.transform().as_affine();
            let corners = [
                DVec2::ZERO,
                DVec2::new(w, 0.0),
                DVec2::new(w, h),
                DVec2::new(0.0, h),
            ];
            for k in 0..4 {
                let (a, b) = (corners[k], corners[(k + 1) % 4]);
                for i in 0..SIDE_STEPS {
                    let t = i as f64 / SIDE_STEPS as f64;
                    out.push(matrix.transform_point2(a.lerp(b, t)));
                }
            }
            0.0
        }
        Content::Instance(instance) => {
            let mut inner = Vec::new();
            let pad = symbol_points(document, instance.symbol(), depth + 1, &mut inner);
            if let Some(deformer) = instance.deformer() {
                let mapper = deformer.mapper();
                for p in &mut inner {
                    *p = mapper.map(*p);
                }
            }
            let matrix = instance.transform().as_affine();
            out.extend(inner.into_iter().map(|p| matrix.transform_point2(p)));
            pad * scale_of(matrix)
        }
        Content::Empty | Content::Camera(_) | Content::Armature(_) => 0.0,
    }
}

fn scale_of(matrix: DAffine2) -> f32 {
    matrix.matrix2.determinant().abs().sqrt() as f32
}

fn shape_points(shape: &Shape, out: &mut Vec<DVec2>) -> f32 {
    let mut current = DVec2::ZERO;
    let mut start = DVec2::ZERO;
    // A straight side bends too, so it is walked as a curve is.
    let line = |from: DVec2, to: DVec2, out: &mut Vec<DVec2>| {
        for i in 1..=CURVE_STEPS {
            out.push(from.lerp(to, i as f64 / CURVE_STEPS as f64));
        }
    };
    // The outline as it is drawn: bent by Asset Warp's pins when it has them, so the box follows.
    let drawn = shape.drawn_path();
    for segment in drawn.iter() {
        match segment {
            PathSegment::MoveTo(p) => {
                current = p.as_vec();
                start = current;
                out.push(current);
            }
            PathSegment::LineTo(p) => {
                line(current, p.as_vec(), out);
                current = p.as_vec();
            }
            PathSegment::CubicTo(c1, c2, p) => {
                let (c1, c2, p) = (c1.as_vec(), c2.as_vec(), p.as_vec());
                for i in 1..=CURVE_STEPS {
                    let t = i as f64 / CURVE_STEPS as f64;
                    let u = 1.0 - t;
                    out.push(
                        current * (u * u * u)
                            + c1 * (3.0 * u * u * t)
                            + c2 * (3.0 * u * t * t)
                            + p * (t * t * t),
                    );
                }
                current = p;
            }
            PathSegment::Close => {
                line(current, start, out);
                current = start;
            }
        }
    }
    shape.stroke().map_or(0.0, |s| s.width() as f32 / 2.0)
}

/// The box around `points` grown by `pad`.
fn around(points: &[DVec2], pad: f32) -> Option<Rect> {
    let first = points.first()?;
    let mut rect = Rect::from_min_max(
        Pos2::new(first.x as f32, first.y as f32),
        Pos2::new(first.x as f32, first.y as f32),
    );
    for p in &points[1..] {
        rect.extend_with(Pos2::new(p.x as f32, p.y as f32));
    }
    Some(rect.expand(pad))
}

/// The box around `content` once bent by `span_deformer` (a keyframe's, in the layer's space),
/// following an instance's own deformer too. `None` when nothing bends it, or it shows nothing:
/// the plain box serves then.
pub fn bent_content_bounds(
    document: &Document,
    content: &Content,
    span_deformer: Option<&Deformer>,
) -> Option<Rect> {
    let own = match content {
        Content::Instance(instance) => instance.deformer().is_some(),
        // A shape Asset Warp has bent is drawn bent, so its box goes round the bent outline.
        Content::Shape(shape) => shape.warp().is_some(),
        _ => false,
    };
    if span_deformer.is_none() && !own {
        return None;
    }
    let mut points = Vec::new();
    let pad = content_points(document, content, 0, &mut points);
    if let Some(deformer) = span_deformer {
        let mapper = deformer.mapper();
        for p in &mut points {
            *p = mapper.map(*p);
        }
    }
    around(&points, pad)
}
