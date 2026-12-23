//! Bending a shape's outline through a deformer into new Bézier curves.
//!
//! A deformer bends straight lines into curves, so every piece of the outline becomes a cubic
//! curve. Its two ends go where the deformer takes them and its handles turn and stretch as the
//! deformer does at those ends, so neighbouring pieces still meet smoothly; where
//! that strays from where the bent outline really runs, the piece is split in two and each half
//! bent the same way. The outline stays a few curves where the bend is gentle and gets more only
//! where it is sharp.

use flare_core::{DocumentPoint, Transform2D};
use glamx::{DAffine2, DVec2};

use super::Mapper;
use crate::shape::{BitmapFill, Gradient, MAX_SEGMENTS, PathSegment, Shape, Stroke};

/// How far, in the units of the space the deformer works in, a bent curve may stray from where
/// the outline really goes before it is split.
const TOLERANCE: f64 = 0.05;

/// The most pieces one segment of an outline is split into.
pub const MAX_PIECES: usize = 64;

/// `shape`, whose points `to_space` takes into the deformer's space, bent by `mapper`. The
/// result is in the deformer's space. Its strokes keep the width they showed, its gradient's ends
/// and its picture fill move with it, and its words are forgotten (it is outlines now). `None`
/// when the bent outline would be larger than a shape may be, or `to_space` is not finite.
pub fn deform_shape(shape: &Shape, to_space: DAffine2, mapper: &Mapper) -> Option<Shape> {
    if !to_space.is_finite() {
        return None;
    }
    let path = deform_path(shape.path(), to_space, mapper)?;
    let mut bent = Shape::new(shape.id(), path, shape.fill())
        .ok()?
        .painted_like(shape);
    // A stroke is as wide as it was drawn, in the shape's own units; in the deformer's space
    // those are scaled by the matrix that took the shape there.
    let scale = to_space.matrix2.determinant().abs().sqrt();
    if let Some(stroke) = shape.stroke()
        && (scale - 1.0).abs() > 1e-9
    {
        bent = bent.restroked(Some(rescaled(stroke, scale)?));
    }
    let point = |p: DocumentPoint| -> Option<DocumentPoint> {
        let at = mapper.map(to_space.transform_point2(p.as_vec()));
        DocumentPoint::new(at.x, at.y).ok()
    };
    if let Some(gradient) = shape.gradient()
        && let (Some(from), Some(to)) = (point(gradient.from()), point(gradient.to()))
        && let Ok(moved) = Gradient::new(
            gradient.kind(),
            from,
            to,
            gradient.spread(),
            gradient.stops(),
        )
    {
        bent = bent.with_gradient(moved);
    }
    if let Some(fill) = shape.bitmap_fill()
        && let Ok(transform) = Transform2D::new(to_space * fill.transform().as_affine())
        && let Ok(moved) = BitmapFill::new(fill.bitmap(), transform, fill.tiled(), fill.smooth())
    {
        bent = bent.with_bitmap_fill(moved);
    }
    Some(bent)
}

fn rescaled(stroke: Stroke, scale: f64) -> Option<Stroke> {
    let width = (stroke.width() * scale).clamp(1e-6, crate::shape::MAX_STROKE_WIDTH);
    Some(
        Stroke::new_with_opacity(width, stroke.color(), stroke.opacity())
            .ok()?
            .with_cap(stroke.cap())
            .with_join(stroke.join())
            .with_style(stroke.style())
            .with_brush(stroke.brush()),
    )
}

/// `path` taken into the deformer's space by `to_space` and bent by `mapper`.
fn deform_path(
    path: &[PathSegment],
    to_space: DAffine2,
    mapper: &Mapper,
) -> Option<Vec<PathSegment>> {
    let mut out = Vec::with_capacity(path.len() * 2);
    let mut current = None;
    let mut start = None;
    for segment in path {
        let space = |p: &DocumentPoint| to_space.transform_point2(p.as_vec());
        match segment {
            PathSegment::MoveTo(p) => {
                let p = space(p);
                out.push(PathSegment::MoveTo(document(mapper.map(p))?));
                current = Some(p);
                start = Some(p);
            }
            PathSegment::LineTo(p) => {
                let (a, b) = (current?, space(p));
                bend(
                    a,
                    a.lerp(b, 1.0 / 3.0),
                    a.lerp(b, 2.0 / 3.0),
                    b,
                    mapper,
                    &mut out,
                )?;
                current = Some(b);
            }
            PathSegment::CubicTo(c1, c2, p) => {
                let a = current?;
                let b = space(p);
                bend(a, space(c1), space(c2), b, mapper, &mut out)?;
                current = Some(b);
            }
            PathSegment::Close => {
                // The closing edge is straight before the bend, but not after it.
                if let (Some(a), Some(b)) = (current, start)
                    && a.distance(b) > 1e-9
                {
                    bend(
                        a,
                        a.lerp(b, 1.0 / 3.0),
                        a.lerp(b, 2.0 / 3.0),
                        b,
                        mapper,
                        &mut out,
                    )?;
                }
                out.push(PathSegment::Close);
                current = None;
            }
        }
        if out.len() > MAX_SEGMENTS {
            return None;
        }
    }
    Some(out)
}

fn document(p: DVec2) -> Option<DocumentPoint> {
    DocumentPoint::new(p.x, p.y).ok()
}

/// Appends the cubic from `a` through handles `c1`, `c2` to `b`, bent: split until each bent
/// piece follows the bent outline, or until `MAX_PIECES`.
fn bend(
    a: DVec2,
    c1: DVec2,
    c2: DVec2,
    b: DVec2,
    mapper: &Mapper,
    out: &mut Vec<PathSegment>,
) -> Option<()> {
    let depth_limit = MAX_PIECES.trailing_zeros();
    let mut stack = vec![(a, c1, c2, b, 0u32)];
    // Pieces are taken from the start of the curve first, so they come out in order.
    while let Some((a, c1, c2, b, depth)) = stack.pop() {
        let (ma, mb) = (mapper.map(a), mapper.map(b));
        let (m1, m2) = (mapper.handle(a, c1, ma), mapper.handle(b, c2, mb));
        let straying = [0.25, 0.5, 0.75].iter().any(|&t| {
            let truth = mapper.map(cubic(a, c1, c2, b, t));
            truth.distance(cubic(ma, m1, m2, mb, t)) > TOLERANCE
        });
        if straying && depth < depth_limit {
            let (left, right) = split(a, c1, c2, b);
            stack.push((right.0, right.1, right.2, right.3, depth + 1));
            stack.push((left.0, left.1, left.2, left.3, depth + 1));
        } else {
            out.push(PathSegment::CubicTo(
                document(m1)?,
                document(m2)?,
                document(mb)?,
            ));
        }
    }
    Some(())
}

fn cubic(a: DVec2, c1: DVec2, c2: DVec2, b: DVec2, t: f64) -> DVec2 {
    let s = 1.0 - t;
    a * (s * s * s) + c1 * (3.0 * s * s * t) + c2 * (3.0 * s * t * t) + b * (t * t * t)
}

type Cubic = (DVec2, DVec2, DVec2, DVec2);

/// The two halves of a cubic, split in the middle.
fn split(a: DVec2, c1: DVec2, c2: DVec2, b: DVec2) -> (Cubic, Cubic) {
    let ab = a.lerp(c1, 0.5);
    let bc = c1.lerp(c2, 0.5);
    let cd = c2.lerp(b, 0.5);
    let abc = ab.lerp(bc, 0.5);
    let bcd = bc.lerp(cd, 0.5);
    let mid = abc.lerp(bcd, 0.5);
    ((a, ab, abc, mid), (mid, bcd, cd, b))
}
