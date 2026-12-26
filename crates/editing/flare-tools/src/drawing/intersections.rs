//! Subdivide the visible merged drawing after occlusion has removed hidden ink.
//! Only a newly placed stroke introduces crossings. Keep untouched paths verbatim.

use flare_core::{Rgba8, ShapeId};
use flare_document::{Content, MAX_ELEMENTS, Shape};
use glamx::DVec2;
use i_overlay::core::fill_rule::FillRule;
use i_overlay::float::slice::FloatSlice;

use super::{DrawRefusal, Merged};
use crate::common::cut::{Contour, fill_piece, hull, hulls_meet, path_of, subpaths};
use crate::common::cut_width::piece_profile;

type Run = Vec<DVec2>;
const EPS: f64 = 1e-8;
const MAX_PAIRS: usize = 1_000_000;

fn runs(shape: &Shape) -> Vec<Run> {
    subpaths(shape.path())
        .into_iter()
        .map(|(mut points, closed)| {
            if closed && points.first() != points.last() {
                points.extend(points.first().copied());
            }
            points.into_iter().map(DVec2::from_array).collect()
        })
        .collect()
}

fn stroke(c: &Content) -> Option<&Shape> {
    match c {
        Content::Shape(s) if s.is_merged() && s.stroke().is_some() && s.fill_is_invisible() => {
            Some(s)
        }
        _ => None,
    }
}

/// Parameter on AB at its intersection with CD. Endpoints on CD count (T joints).
fn crossing(a: DVec2, b: DVec2, c: DVec2, d: DVec2) -> Option<f64> {
    let (ab, cd) = (b - a, d - c);
    let det = ab.perp_dot(cd);
    if !det.is_finite() || det.abs() <= f64::EPSILON {
        return None;
    }
    let t = (c - a).perp_dot(cd) / det;
    let u = (c - a).perp_dot(ab) / det;
    ((-EPS..=1. + EPS).contains(&t) && (-EPS..=1. + EPS).contains(&u)).then(|| t.clamp(0., 1.))
}

fn split(run: &Run, cutters: &[Run], budget: &mut usize) -> Result<Vec<Run>, DrawRefusal> {
    let mut pieces = Vec::new();
    let mut current = vec![run[0]];
    for (i, pair) in run.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        let mut ts = Vec::new();
        for cutter in cutters {
            *budget = budget
                .checked_sub(cutter.len() - 1)
                .ok_or(DrawRefusal::TooMany)?;
            for edge in cutter.windows(2) {
                if let Some(t) = crossing(a, b, edge[0], edge[1])
                    && t > EPS
                    && (t < 1. - EPS || i + 2 < run.len())
                {
                    ts.push(t);
                }
            }
        }
        ts.sort_by(f64::total_cmp);
        ts.dedup_by(|a, b| (*a - *b).abs() < EPS);
        for t in ts {
            if pieces.len() >= MAX_ELEMENTS {
                return Err(DrawRefusal::TooMany);
            }
            let p = a + (b - a) * t;
            current.push(p);
            pieces.push(std::mem::replace(&mut current, vec![p]));
        }
        if current.last().is_none_or(|p| p.distance(b) > EPS) {
            current.push(b);
        }
    }
    if current.len() > 1 {
        pieces.push(current);
    }
    Ok(pieces)
}

fn divide(
    shape: &Shape,
    cutters: &[Run],
    budget: &mut usize,
) -> Result<Option<Vec<Shape>>, DrawRefusal> {
    if cutters.is_empty() {
        return Ok(None);
    }
    if shape.stroke().is_some() && !shape.fill_is_invisible() {
        // Break Apart leaves a fill and its outline as one shape. They are divided apart, as
        // each is by itself, so that cutting the outline does not lose the fill.
        let (fill, line) = super::merge::split(shape);
        let mut changed = false;
        let mut both = Vec::new();
        for part in [fill, line].into_iter().flatten() {
            match divide(&part, cutters, budget)? {
                Some(parts) => {
                    changed = true;
                    both.extend(parts);
                }
                None => both.push(part),
            }
        }
        return Ok(changed.then_some(both));
    }
    if let Some(ink) = shape.stroke() {
        let mut changed = false;
        let mut result = Vec::new();
        for run in runs(shape) {
            let parts = split(&run, cutters, budget)?;
            changed |= parts.len() > 1;
            if result.len() + parts.len() > MAX_ELEMENTS {
                return Err(DrawRefusal::TooMany);
            }
            // A varying stroke: each piece keeps the part of its profile it covers.
            let line: Contour = run.iter().map(|p| p.to_array()).collect();
            result.extend(parts.into_iter().map(|part| {
                let piece: Contour = part.iter().map(|p| p.to_array()).collect();
                let width = shape.width().and_then(|w| piece_profile(w, &line, &piece));
                (piece, width)
            }));
        }
        if !changed {
            return Ok(None);
        }
        let mut shapes = Vec::new();
        for (piece, width) in result {
            let path = path_of(&[piece], false).ok_or(DrawRefusal::TooMany)?;
            let line = Shape::new(ShapeId::new(), path, Rgba8::TRANSPARENT)
                .map_err(|_| DrawRefusal::TooMany)?;
            let line = line.with_stroke(ink).merged(true);
            shapes.push(match width {
                Some(width) => line.with_width(width),
                None => line,
            });
        }
        return Ok(Some(shapes));
    }
    let areas: Vec<_> = subpaths(shape.path())
        .into_iter()
        .map(|(c, _)| c)
        .filter(|c| c.len() >= 3)
        .collect();
    let lines: Vec<Contour> = cutters
        .iter()
        .map(|r| r.iter().map(|p| p.to_array()).collect())
        .collect();
    let cost = areas
        .iter()
        .map(Vec::len)
        .sum::<usize>()
        .saturating_mul(lines.iter().map(Vec::len).sum());
    *budget = budget.checked_sub(cost).ok_or(DrawRefusal::TooMany)?;
    if areas.is_empty() {
        return Ok(None);
    }
    let parts = areas.slice_by(&lines, FillRule::NonZero);
    if parts.len() < 2 {
        return Ok(None);
    }
    if parts.len() > MAX_ELEMENTS {
        return Err(DrawRefusal::TooMany);
    }
    parts
        .iter()
        .map(|part| fill_piece(shape, part).ok_or(DrawRefusal::TooMany))
        .collect::<Result<Vec<_>, _>>()
        .map(Some)
}

pub(super) fn subdivide(merged: Merged) -> Result<Merged, DrawRefusal> {
    let fresh = |i| merged.placed.binary_search(&i).is_ok();
    let lines: Vec<_> = merged
        .elements
        .iter()
        .enumerate()
        .filter_map(|(i, c)| Some((i, stroke(c)?, hull(stroke(c)?.path())?)))
        .collect();
    if !lines.iter().any(|(i, ..)| fresh(*i)) {
        return Ok(merged);
    }
    let new_lines: Vec<_> = lines.iter().copied().filter(|(i, ..)| fresh(*i)).collect();
    let mut budget = MAX_PAIRS;
    let mut result = Merged {
        elements: Vec::new(),
        placed: Vec::new(),
    };
    for (i, element) in merged.elements.iter().enumerate() {
        let start = result.elements.len();
        let mut parts = None;
        if let Content::Shape(shape) = element
            && shape.is_merged()
        {
            let mut cutters = Vec::new();
            let reach = hull(shape.path());
            let candidates = if fresh(i) { &lines } else { &new_lines };
            for &(j, line, bounds) in candidates {
                if i == j {
                    continue;
                }
                budget = budget.checked_sub(1).ok_or(DrawRefusal::TooMany)?;
                if reach.is_some_and(|here| hulls_meet(here, bounds)) {
                    budget = budget
                        .checked_sub(line.path().len())
                        .ok_or(DrawRefusal::TooMany)?;
                    if shape.path() != line.path() {
                        cutters.extend(runs(line));
                    }
                }
            }
            parts = divide(shape, &cutters, &mut budget)?;
        }
        if let Some(parts) = parts {
            result
                .elements
                .extend(parts.into_iter().map(Content::Shape));
        } else {
            result.elements.push(element.clone());
        }
        if result.elements.len() > MAX_ELEMENTS {
            return Err(DrawRefusal::TooMany);
        }
        if fresh(i) {
            result.placed.extend(start..result.elements.len());
        }
    }
    Ok(join_straight(result))
}

/// Remove only a redundant joint. A third line at that point needs the joint
/// for selection, and a dash pattern needs its original starting position.
fn join_straight(mut merged: Merged) -> Merged {
    use flare_document::{PathSegment, StrokeStyle};
    use std::collections::HashMap;
    // Each participant computes the crossing from its own parameter. Rounding
    // can put the two results a few ulps apart. Count them as the same junction
    // so a straight continuation cannot erase the crossing just created.
    let key = |p: DVec2| ((p.x / EPS).round() as i64, (p.y / EPS).round() as i64);
    let mut ends = HashMap::<_, (usize, usize)>::new();
    let mut straight = HashMap::new();
    let mut remaining = MAX_PAIRS;
    for (i, element) in merged.elements.iter().enumerate() {
        let Some(s) = stroke(element) else { continue };
        let Some(left) = remaining.checked_sub(s.path().len()) else {
            return merged;
        };
        remaining = left;
        for p in s.path() {
            if let PathSegment::MoveTo(p) | PathSegment::LineTo(p) | PathSegment::CubicTo(_, _, p) =
                p
            {
                let (count, indices) = ends.entry(key(p.as_vec())).or_default();
                *count += 1;
                // For exactly two participants, XOR with either index gives the other.
                *indices ^= i;
            }
        }
        if let [PathSegment::MoveTo(a), PathSegment::LineTo(b)] = s.path()
            && let Some(ink) = s.stroke()
            && ink.style() == StrokeStyle::Solid
            && s.width().is_none()
        {
            straight.insert(i, ([a.as_vec(), b.as_vec()], ink));
        }
    }
    let mut gone = vec![false; merged.elements.len()];
    for &i in &merged.placed {
        let Some(&([a, b], ink)) = straight.get(&i) else {
            continue;
        };
        if gone[i] {
            continue;
        }
        let mut pair = [a, b];
        for side in [0, 1] {
            let Some(&(2, indices)) = ends.get(&key(pair[side])) else {
                continue;
            };
            let j = indices ^ i;
            if gone[j] || i == j {
                continue;
            }
            let Some(&([c, d], other)) = straight.get(&j) else {
                continue;
            };
            let far = if c == pair[side] {
                d
            } else if d == pair[side] {
                c
            } else {
                continue;
            };
            let u = far - pair[side];
            let v = pair[1 - side] - pair[side];
            if ink != other || u.dot(v) >= 0. || u.perp_dot(v).abs() > EPS {
                continue;
            }
            let mut next = pair;
            next[side] = far;
            if let Some(joined) = Shape::line(ShapeId::new(), next[0].into(), next[1].into(), ink) {
                merged.elements[i] = Content::Shape(joined.merged(true));
                pair = next;
                straight.insert(i, (pair, ink));
                gone[j] = true;
            }
        }
    }
    let mut placed = Vec::new();
    let mut elements = Vec::new();
    for (i, c) in merged.elements.into_iter().enumerate() {
        if !gone[i] {
            if merged.placed.binary_search(&i).is_ok() {
                placed.push(elements.len());
            }
            elements.push(c);
        }
    }
    Merged { elements, placed }
}
