//! A double click follows the joints of a stroke, or picks a fill with its ink.
//! A drawing object, symbol or a different keyframe never enters the search.
use crate::common::{
    SpanRef,
    cut::{Contour, subpaths},
    find_span,
};
use crate::reshape::JOIN;
use flare_core::SceneId;
use flare_document::{Content, Document, PathSegment, Shape};
use glamx::DVec2;
use std::collections::HashMap;

const MAX_POINTS: usize = 100_000;
const MAX_COMPARISONS: usize = 1_000_000;

fn vertices(shape: &Shape) -> impl Iterator<Item = DVec2> + '_ {
    shape.path().iter().filter_map(|p| match p {
        PathSegment::MoveTo(p) | PathSegment::LineTo(p) | PathSegment::CubicTo(_, _, p) => {
            Some(p.as_vec())
        }
        PathSegment::Close => None,
    })
}

/// Include boundary points. Nonzero winding leaves the holes of compound paths empty.
fn on_fill(area: &[Contour], at: DVec2, budget: &mut usize) -> Option<bool> {
    let mut winding = 0;
    for ring in area {
        for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
            *budget = budget.checked_sub(1)?;
            let (a, b) = (DVec2::from_array(*a), DVec2::from_array(*b));
            let d = b - a;
            let u = (at - a).dot(d) / d.length_squared().max(f64::EPSILON);
            if (a + d * u.clamp(0., 1.)).distance(at) <= JOIN {
                return Some(true);
            }
            if (a.y > at.y) != (b.y > at.y) && a.x + (at.y - a.y) * d.x / d.y > at.x {
                winding += if b.y > a.y { 1 } else { -1 };
            }
        }
    }
    Some(winding != 0)
}

/// Additional elements picked with the primary element. Bail out as a whole if
/// the frame exceeds the search budget, leaving the single click intact.
pub fn connected(document: &Document, scene: SceneId, at: SpanRef) -> Option<Vec<SpanRef>> {
    let span = find_span(document, scene, at)?;
    let Content::Shape(picked) = span.element(at.element)? else {
        return None;
    };
    if !picked.is_merged() {
        return None;
    }
    let mut lines = Vec::new();
    let mut remaining = MAX_POINTS;
    for (index, c) in span.elements().enumerate() {
        if let Content::Shape(s) = c
            && s.is_merged()
            && s.stroke().is_some()
        {
            remaining = remaining.checked_sub(s.path().len())?;
            lines.push((index, s));
        }
    }
    let mut budget = MAX_COMPARISONS;
    let mut out = Vec::new();
    if picked.stroke().is_none() {
        if picked.path().len() > MAX_POINTS {
            return None;
        }
        let area: Vec<_> = subpaths(picked.path())
            .into_iter()
            .map(|(c, _)| c)
            .collect();
        for (index, line) in lines {
            let mut inside = true;
            for (path, _) in subpaths(line.path()) {
                for p in path {
                    if !on_fill(&area, DVec2::from_array(p), &mut budget)? {
                        inside = false;
                        break;
                    }
                }
            }
            if inside {
                out.push(at.with_element(index));
            }
        }
        return Some(out);
    }
    let cell = |p: DVec2| ((p.x / JOIN).floor() as i64, (p.y / JOIN).floor() as i64);
    let mut by_cell = HashMap::<_, Vec<_>>::new();
    let mut seen = vec![false; lines.len()];
    let mut todo = Vec::new();
    for (i, (index, line)) in lines.iter().enumerate() {
        if *index == at.element {
            seen[i] = true;
            todo.push(i);
        }
        for p in vertices(line) {
            by_cell.entry(cell(p)).or_default().push((i, p));
        }
    }
    while let Some(i) = todo.pop() {
        for p in vertices(lines[i].1) {
            let (x, y) = cell(p);
            for u in x.saturating_sub(1)..=x.saturating_add(1) {
                for v in y.saturating_sub(1)..=y.saturating_add(1) {
                    let Some(bucket) = by_cell.get(&(u, v)) else {
                        continue;
                    };
                    for &(other, q) in bucket {
                        budget = budget.checked_sub(1)?;
                        if !seen[other] && p.distance(q) <= JOIN {
                            seen[other] = true;
                            todo.push(other);
                            out.push(at.with_element(lines[other].0));
                        }
                    }
                }
            }
        }
    }
    Some(out)
}
