//! Cutting an area out of a shape, as the Eraser rubs one out and a merged fill covers one: its
//! fill loses the area, its line loses the stretches inside it. A shape's fill and its line are cut apart, so what is left of a filled,
//! outlined shape is a fill and a line, as erasing does in Animate: the cut edge of a fill gets no
//! outline of its own.

use super::cut_width::{owner, piece_profile};
use flare_core::{DocumentPoint, Rgba8, ShapeId};
use flare_document::{MAX_SEGMENTS, PathSegment, Shape};
use glamx::DVec2;
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::clip::FloatClip;
use i_overlay::float::single::SingleFloatOverlay;
use i_overlay::string::clip::ClipRule;

/// Straight pieces a curve of a shape is flattened into.
const CURVE_STEPS: usize = 16;

pub(crate) type Contour = Vec<[f64; 2]>;

/// What erasing did to one shape.
#[derive(Clone, Debug, PartialEq)]
pub enum Cut {
    /// The eraser missed it.
    Untouched,
    /// What is left of it, in drawing order (the fill, then the line); empty when nothing is.
    Left(Vec<Shape>),
}

/// The points of each subpath of `path`, curves flattened, and whether the subpath was closed.
pub(crate) fn subpaths(path: &[PathSegment]) -> Vec<(Contour, bool)> {
    let mut out: Vec<(Contour, bool)> = Vec::new();
    let mut current: Contour = Vec::new();
    let mut at = DVec2::ZERO;
    let flush = |current: &mut Contour, out: &mut Vec<(Contour, bool)>, closed: bool| {
        if current.len() >= 2 {
            out.push((std::mem::take(current), closed));
        } else {
            current.clear();
        }
    };
    for segment in path {
        match *segment {
            PathSegment::MoveTo(p) => {
                flush(&mut current, &mut out, false);
                at = p.as_vec();
                current.push([at.x, at.y]);
            }
            PathSegment::LineTo(p) => {
                at = p.as_vec();
                current.push([at.x, at.y]);
            }
            PathSegment::CubicTo(c1, c2, p) => {
                let (from, c1, c2, to) = (at, c1.as_vec(), c2.as_vec(), p.as_vec());
                for step in 1..=CURVE_STEPS {
                    let t = step as f64 / CURVE_STEPS as f64;
                    let u = 1.0 - t;
                    let q = from * (u * u * u)
                        + c1 * (3.0 * t * u * u)
                        + c2 * (3.0 * t * t * u)
                        + to * (t * t * t);
                    current.push([q.x, q.y]);
                }
                at = to;
            }
            PathSegment::Close => {
                let start = current.first().copied();
                flush(&mut current, &mut out, true);
                if let Some(start) = start {
                    at = DVec2::new(start[0], start[1]);
                    current.push(start);
                }
            }
        }
    }
    flush(&mut current, &mut out, false);
    out
}

/// A path of straight segments through `contours`, each closed or left open.
pub(crate) fn path_of(contours: &[Contour], closed: bool) -> Option<Vec<PathSegment>> {
    let point = |p: &[f64; 2]| DocumentPoint::new(p[0], p[1]).ok();
    let mut path = Vec::new();
    for contour in contours.iter().filter(|c| c.len() >= 2) {
        path.push(PathSegment::MoveTo(point(&contour[0])?));
        for p in &contour[1..] {
            path.push(PathSegment::LineTo(point(p)?));
        }
        if closed {
            path.push(PathSegment::Close);
        }
    }
    (!path.is_empty() && path.len() <= MAX_SEGMENTS).then_some(path)
}

/// The box round a path's points, control points included (a curve stays inside them), found
/// without flattening anything, so a crowd of far-off shapes is passed over cheaply.
pub(crate) fn hull(path: &[PathSegment]) -> Option<([f64; 2], [f64; 2])> {
    let mut lo = [f64::MAX; 2];
    let mut hi = [f64::MIN; 2];
    let mut any = false;
    let mut take = |p: &DocumentPoint| {
        let v = p.as_vec();
        lo = [lo[0].min(v.x), lo[1].min(v.y)];
        hi = [hi[0].max(v.x), hi[1].max(v.y)];
        any = true;
    };
    for segment in path {
        match segment {
            PathSegment::MoveTo(p) | PathSegment::LineTo(p) => take(p),
            PathSegment::CubicTo(a, b, c) => {
                take(a);
                take(b);
                take(c);
            }
            PathSegment::Close => {}
        }
    }
    any.then_some((lo, hi))
}

/// Whether two boxes from [`hull`] overlap.
pub(crate) fn hulls_meet(a: ([f64; 2], [f64; 2]), b: ([f64; 2], [f64; 2])) -> bool {
    a.0[0] <= b.1[0] && b.0[0] <= a.1[0] && a.0[1] <= b.1[1] && b.0[1] <= a.1[1]
}

/// Whether the boxes round `a` and `b` overlap.
pub(crate) fn boxes_meet(a: &[Contour], b: &[Contour]) -> bool {
    if a.is_empty() || b.is_empty() {
        return false;
    }
    let bounds = |contours: &[Contour]| {
        contours.iter().flatten().fold(
            ([f64::MAX, f64::MAX], [f64::MIN, f64::MIN]),
            |(lo, hi), p| {
                (
                    [lo[0].min(p[0]), lo[1].min(p[1])],
                    [hi[0].max(p[0]), hi[1].max(p[1])],
                )
            },
        )
    };
    let ((alo, ahi), (blo, bhi)) = (bounds(a), bounds(b));
    alo[0] <= bhi[0] && blo[0] <= ahi[0] && alo[1] <= bhi[1] && blo[1] <= ahi[1]
}

/// `shape` with the inside of the closed outlines `eraser` (one for each place the eraser went)
/// taken out of it. A shape made from
/// text is left alone, as Animate asks for text to be broken apart before it is erased; so is a
/// shape whose cut would not be a valid path (too many pieces for one shape), rather than losing
/// it.
pub fn cut(shape: &Shape, eraser: &[Vec<DVec2>]) -> Cut {
    let eraser: Vec<Contour> = eraser
        .iter()
        .filter(|outline| outline.len() >= 3)
        .map(|outline| outline.iter().map(|p| [p.x, p.y]).collect())
        .collect();
    if eraser.is_empty() || shape.text().is_some() {
        return Cut::Untouched;
    }
    let parts = subpaths(shape.path());
    let all: Vec<Contour> = parts.iter().map(|(c, _)| c.clone()).collect();
    if !boxes_meet(&all, &eraser) {
        return Cut::Untouched;
    }
    let mut touched = false;
    let mut left = Vec::new();

    let filled = !shape.fill_is_invisible();
    if filled {
        // Every subpath of a fill is closed when it is painted, so every one is an area here.
        let areas: Vec<Contour> = all.iter().filter(|c| c.len() >= 3).cloned().collect();
        let overlap = areas.overlay(&eraser, OverlayRule::Intersect, FillRule::NonZero);
        if overlap.is_empty() {
            left.push(Some(shape.clone().restroked(None)));
        } else {
            touched = true;
            let rest: Vec<Contour> = areas
                .overlay(&eraser, OverlayRule::Difference, FillRule::NonZero)
                .into_iter()
                .flatten()
                .collect();
            if !rest.is_empty() {
                left.push(fill_piece(shape, &rest));
            }
        }
    }
    if let Some(stroke) = shape.stroke() {
        // A closed subpath's line runs back to where it began.
        let lines: Vec<Contour> = parts
            .iter()
            .map(|(c, closed)| {
                let mut line = c.clone();
                if *closed && c.first() != c.last() {
                    line.extend(c.first().copied());
                }
                line
            })
            .collect();
        let inside = lines.clip_by(
            &eraser,
            FillRule::NonZero,
            ClipRule {
                invert: false,
                boundary_included: false,
            },
        );
        if inside.is_empty() {
            let line = Shape::new(ShapeId::new(), shape.path().to_vec(), Rgba8::TRANSPARENT)
                .ok()
                .map(|s| s.with_stroke(stroke).merged(shape.is_merged()));
            left.push(line);
        } else {
            touched = true;
            let outside = lines.clip_by(
                &eraser,
                FillRule::NonZero,
                ClipRule {
                    invert: true,
                    boundary_included: false,
                },
            );
            if let Some(width) = shape.width() {
                // A varying stroke: each piece keeps the part of its profile it covers.
                for piece in &outside {
                    let profile = piece
                        .first()
                        .and_then(|p| owner(&lines, *p))
                        .and_then(|i| piece_profile(width, lines.get(i)?, piece));
                    let made = path_of(std::slice::from_ref(piece), false)
                        .and_then(|path| Shape::new(ShapeId::new(), path, Rgba8::TRANSPARENT).ok())
                        .map(|s| s.with_stroke(stroke).merged(shape.is_merged()));
                    left.push(match (made, profile) {
                        (Some(s), Some(p)) => Some(s.with_width(p)),
                        (made, _) => made,
                    });
                }
            } else if !outside.is_empty() {
                let line = path_of(&outside, false)
                    .and_then(|path| Shape::new(ShapeId::new(), path, Rgba8::TRANSPARENT).ok())
                    .map(|s| s.with_stroke(stroke).merged(shape.is_merged()));
                left.push(line);
            }
        }
    }
    if !touched {
        return Cut::Untouched;
    }
    // A piece that could not be made would be lost: keep the whole shape instead.
    match left.into_iter().collect::<Option<Vec<Shape>>>() {
        Some(pieces) => Cut::Left(pieces),
        None => Cut::Untouched,
    }
}

/// The fill of `shape` over `rest`, its colour, gradient or bitmap kept, with no line. What is left of
/// merged drawing is merged drawing still.
pub(crate) fn fill_piece(shape: &Shape, rest: &[Contour]) -> Option<Shape> {
    let path = path_of(rest, true)?;
    let piece = Shape::new(ShapeId::new(), path, shape.fill())
        .ok()?
        .merged(shape.is_merged());
    Some(match (shape.bitmap_fill(), shape.gradient()) {
        (Some(bitmap), _) => piece.with_bitmap_fill(bitmap),
        (None, Some(gradient)) => piece.with_gradient(gradient),
        (None, None) => piece,
    })
}

/// What of `shape` lies inside the closed outlines `area`: its fill over the area and its line's
/// stretches inside it, as separate pieces, in drawing order. What [`cut`] takes away, kept; text
/// keeps nothing.
pub(crate) fn inside(shape: &Shape, area: &[Vec<DVec2>]) -> Vec<Shape> {
    let area: Vec<Contour> = area
        .iter()
        .filter(|outline| outline.len() >= 3)
        .map(|outline| outline.iter().map(|p| [p.x, p.y]).collect())
        .collect();
    if area.is_empty() || shape.text().is_some() {
        return Vec::new();
    }
    let parts = subpaths(shape.path());
    let mut kept = Vec::new();
    if !shape.fill_is_invisible() {
        let areas: Vec<Contour> = parts
            .iter()
            .map(|(c, _)| c.clone())
            .filter(|c| c.len() >= 3)
            .collect();
        let over: Vec<Contour> = areas
            .overlay(&area, OverlayRule::Intersect, FillRule::NonZero)
            .into_iter()
            .flatten()
            .collect();
        if !over.is_empty()
            && let Some(piece) = fill_piece(shape, &over)
        {
            kept.push(piece);
        }
    }
    if let Some(stroke) = shape.stroke() {
        let lines: Vec<Contour> = parts
            .iter()
            .map(|(c, closed)| {
                let mut line = c.clone();
                if *closed && c.first() != c.last() {
                    line.extend(c.first().copied());
                }
                line
            })
            .collect();
        let within = lines.clip_by(
            &area,
            FillRule::NonZero,
            ClipRule {
                invert: false,
                boundary_included: false,
            },
        );
        if let Some(line) = path_of(&within, false)
            .and_then(|path| Shape::new(ShapeId::new(), path, Rgba8::TRANSPARENT).ok())
            .map(|s| s.with_stroke(stroke).merged(shape.is_merged()))
        {
            kept.push(line);
        }
    }
    kept
}
