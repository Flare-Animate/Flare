//! Drawn shapes: contours and fills turned into document shapes.

use crate::edges::{self, Contour, Segment};
use crate::xml::Node;
use flare_core::{Rgba8, ShapeId};
use flare_document::{BitmapFill, Content, PathSegment, Shape, Stroke};
use std::collections::{BTreeMap, HashMap};

use flare_document::{Cap, Join};

/// A stroke as read from a file: width, color, and how its ends and corners look.
pub(crate) type StrokeSpec = (f64, Rgba8, Cap, Join);

/// A shape's styles and edges, read from whatever file it came from: fills and strokes by their
/// index (`None` for a style that cannot be imported), and the edges each style borders.
pub(crate) struct ShapeParts {
    pub(crate) fills: HashMap<u32, Option<Rgba8>>,
    /// Fills that are linear gradients, by the same index; their color in `fills` is the flat one.
    pub(crate) gradients: HashMap<u32, super::gradient::LinearFill>,
    /// Fills that are library pictures, by the same index; their color in `fills` is the flat one.
    pub(crate) pictures: HashMap<u32, super::bitmap_fill::BitmapFillSpec>,
    pub(crate) strokes: HashMap<u32, Option<StrokeSpec>>,
    pub(crate) fill_edges: BTreeMap<u32, Vec<Segment>>,
    pub(crate) stroke_edges: BTreeMap<u32, Vec<Segment>>,
}

use super::*;

impl Importer {
    pub(super) fn shape(&mut self, node: &Node, place: &str) -> Vec<Content> {
        let mut fills: HashMap<u32, Option<Rgba8>> = HashMap::new();
        let mut gradients = HashMap::new();
        let mut pictures = HashMap::new();
        for style in node
            .child("fills")
            .into_iter()
            .flat_map(|f| f.children_named("FillStyle"))
        {
            let Some(index) = style.attr("index").and_then(|v| v.parse().ok()) else {
                continue;
            };
            if let Some(picture) = self.bitmap_fill(style, place) {
                pictures.insert(index, picture);
                fills.insert(index, Some(super::bitmap_fill::PICTURE_FLAT));
                continue;
            }
            let solid = style
                .child("SolidColor")
                .and_then(|c| color_from(c.attr("color").unwrap_or("#000000"), c.attr("alpha")));
            let gradient = if solid.is_none() {
                super::gradient::read(style)
            } else {
                None
            };
            if let Some(read) = &gradient {
                if read.extra_stops {
                    self.note(
                        Severity::Warning,
                        place,
                        "a gradient with more than 15 stops is imported as one color",
                    );
                }
                if let Some(linear) = read.linear.clone() {
                    gradients.insert(index, linear);
                }
            }
            let color = solid.or(gradient.map(|read| read.flat));
            if color.is_none() {
                self.note(
                    Severity::Unsupported,
                    place,
                    "bitmap fills are not imported",
                );
            }
            fills.insert(index, color);
        }
        let mut strokes: HashMap<u32, Option<StrokeSpec>> = HashMap::new();
        for style in node
            .child("strokes")
            .into_iter()
            .flat_map(|s| s.children_named("StrokeStyle"))
        {
            let Some(index) = style.attr("index").and_then(|v| v.parse().ok()) else {
                continue;
            };
            let solid = style.child("SolidStroke");
            let color = solid
                .and_then(|s| s.child("fill"))
                .and_then(|f| f.child("SolidColor"))
                .and_then(|c| color_from(c.attr("color").unwrap_or("#000000"), c.attr("alpha")));
            let weight = solid.map_or(Some(1.0), |s| {
                s.attr("weight")
                    .map_or(Some(1.0), |w| w.parse::<f64>().ok())
            });
            let cap = match solid.and_then(|s| s.attr("caps")) {
                Some("none") => Cap::Butt,
                Some("square") => Cap::Square,
                _ => Cap::Round,
            };
            let join = match solid.and_then(|s| s.attr("joints")) {
                Some("bevel") => Join::Bevel,
                Some("miter") => Join::Miter,
                _ => Join::Round,
            };
            let resolved = color.zip(weight).map(|(c, w)| (w, c, cap, join));
            if resolved.is_none() {
                self.note(
                    Severity::Unsupported,
                    place,
                    "only solid strokes are imported",
                );
            }
            strokes.insert(index, resolved);
        }

        let mut fill_edges: BTreeMap<u32, Vec<Segment>> = BTreeMap::new();
        let mut stroke_edges: BTreeMap<u32, Vec<Segment>> = BTreeMap::new();
        for edge in node
            .child("edges")
            .into_iter()
            .flat_map(|e| e.children_named("Edge"))
        {
            let segments = match edges::decode_edges(edge.attr("edges").unwrap_or_default()) {
                Ok(segments) => segments,
                Err(error) => {
                    self.note(
                        Severity::Unsupported,
                        place,
                        format!("an edge with bad data was skipped ({error})"),
                    );
                    continue;
                }
            };
            let index = |key: &str| {
                edge.attr(key)
                    .and_then(|v| v.parse::<u32>().ok())
                    .filter(|i| *i > 0)
            };
            // The right-hand fill follows the edge direction, the left-hand one is reversed so
            // each fill's boundary is oriented consistently.
            if let Some(i) = index("fillStyle1") {
                fill_edges
                    .entry(i)
                    .or_default()
                    .extend(segments.iter().copied());
            }
            if let Some(i) = index("fillStyle0") {
                fill_edges
                    .entry(i)
                    .or_default()
                    .extend(segments.iter().rev().map(Segment::reversed));
            }
            if let Some(i) = index("strokeStyle") {
                stroke_edges
                    .entry(i)
                    .or_default()
                    .extend(segments.iter().copied());
            }
        }

        self.shapes_from(
            ShapeParts {
                fills,
                gradients,
                pictures,
                strokes,
                fill_edges,
                stroke_edges,
            },
            place,
        )
    }

    /// The document shapes for `parts`: one per fill, with the stroke that runs along exactly its
    /// edges as its outline, then one per stroke left over.
    pub(crate) fn shapes_from(&mut self, parts: ShapeParts, place: &str) -> Vec<Content> {
        let ShapeParts {
            fills,
            gradients,
            pictures,
            strokes,
            fill_edges,
            stroke_edges,
        } = parts;
        let mut out = Vec::new();
        // Strokes that became the outline of a fill, so they are not drawn a second time.
        let mut outlines: std::collections::HashSet<u32> = std::collections::HashSet::new();
        for (index, segments) in fill_edges {
            let Some(Some(color)) = fills.get(&index).copied() else {
                continue;
            };
            let contours = edges::chain(&segments);
            if contours.iter().any(|c| !c.closed) {
                self.note(Severity::Info, place, "an open fill outline was closed");
            }
            // A stroke along exactly the fill's edges is its outline: one shape, as drawn here,
            // rather than a fill and a line on a layer of their own.
            let outline = stroke_edges
                .iter()
                .filter(|(i, _)| !outlines.contains(*i))
                .find(|(i, s)| matches!(strokes.get(*i), Some(Some(_))) && same_edges(&segments, s))
                .and_then(|(i, _)| strokes.get(i).copied().flatten().map(|spec| (*i, spec)));
            if let Some((i, _)) = outline {
                outlines.insert(i);
            }
            let before = out.len();
            self.push_shape(
                &mut out,
                &contours,
                color,
                outline.map(|(_, spec)| spec),
                true,
                place,
            );
            if let (Some(picture), true) = (pictures.get(&index).copied(), out.len() == before + 1)
                && let Some(Content::Shape(shape)) = out.pop()
            {
                match BitmapFill::new(picture.bitmap, picture.transform, picture.tiled, true) {
                    Ok(fill) => out.push(Content::Shape(shape.with_bitmap_fill(fill))),
                    Err(error) => {
                        out.push(Content::Shape(shape));
                        self.note(
                            Severity::Unsupported,
                            place,
                            format!("a bitmap fill is not imported ({error})"),
                        );
                    }
                }
            }
            if let Some(fill) = gradients.get(&index).filter(|_| out.len() == before + 1) {
                let placed = shape_bounds(&contours).and_then(|b| super::gradient::place(fill, b));
                match placed {
                    Some(gradient) => {
                        if let Some(Content::Shape(shape)) = out.pop() {
                            out.push(Content::Shape(shape.with_gradient(gradient)));
                        }
                    }
                    None => self.note(
                        Severity::Warning,
                        place,
                        "a gradient that does not sit on its shape in the file is imported as one color",
                    ),
                }
            }
        }
        for (index, segments) in stroke_edges {
            if outlines.contains(&index) {
                continue;
            }
            let Some(Some((weight, color, cap, join))) = strokes.get(&index).copied() else {
                continue;
            };
            let contours = edges::chain(&segments);
            self.push_shape(
                &mut out,
                &contours,
                Rgba8::TRANSPARENT,
                Some((weight, color, cap, join)),
                false,
                place,
            );
        }
        out
    }

    pub(crate) fn push_shape(
        &mut self,
        out: &mut Vec<Content>,
        contours: &[Contour],
        fill: Rgba8,
        stroke: Option<StrokeSpec>,
        close: bool,
        place: &str,
    ) {
        // Edge coordinates are twips; document units are pixels.
        let point = |(x, y): edges::Point| flare_core::DocumentPoint::new(x / 20.0, y / 20.0).ok();
        let mut path = Vec::new();
        for contour in contours {
            let Some(first) = contour.segments.first().and_then(|s| point(s.from())) else {
                continue;
            };
            path.push(PathSegment::MoveTo(first));
            for segment in &contour.segments {
                let converted = match *segment {
                    Segment::Line { to, .. } => point(to).map(PathSegment::LineTo),
                    Segment::Quad { from, ctrl, to } => {
                        let (c1, c2) = edges::quad_to_cubic(from, ctrl, to);
                        point(c1)
                            .zip(point(c2))
                            .zip(point(to))
                            .map(|((a, b), c)| PathSegment::CubicTo(a, b, c))
                    }
                };
                if let Some(c) = converted {
                    path.push(c);
                }
            }
            if close || contour.closed {
                path.push(PathSegment::Close);
            }
        }
        if path.is_empty() {
            return;
        }
        match Shape::new(ShapeId::new(), path, fill) {
            Ok(shape) => {
                let shape = match stroke {
                    Some((weight, color, cap, join)) => match Stroke::new(weight, color) {
                        Ok(stroke) => shape.with_stroke(stroke.with_cap(cap).with_join(join)),
                        Err(error) => {
                            self.note(
                                Severity::Unsupported,
                                place,
                                format!("a stroke was skipped ({error})"),
                            );
                            return;
                        }
                    },
                    None => shape,
                };
                out.push(Content::Shape(shape));
            }
            Err(error) => self.note(
                Severity::Unsupported,
                place,
                format!("a shape was skipped ({error})"),
            ),
        }
    }
}

/// Whether two sets of edges are the same lines and curves, whichever way each is traversed.
fn same_edges(a: &[Segment], b: &[Segment]) -> bool {
    fn key(segment: &Segment) -> [u64; 7] {
        let bits = |(x, y): edges::Point| [x.to_bits(), y.to_bits()];
        let order =
            |p: edges::Point, q: edges::Point| p.0.total_cmp(&q.0).then(p.1.total_cmp(&q.1));
        let (from, to) = (segment.from(), segment.to());
        let (first, last) = if order(from, to).is_le() {
            (from, to)
        } else {
            (to, from)
        };
        let (kind, ctrl) = match *segment {
            Segment::Line { .. } => (0, (0.0, 0.0)),
            Segment::Quad { ctrl, .. } => (1, ctrl),
        };
        let [a0, a1] = bits(first);
        let [b0, b1] = bits(last);
        let [c0, c1] = bits(ctrl);
        [kind, a0, a1, b0, b1, c0, c1]
    }
    if a.len() != b.len() {
        return false;
    }
    let mut left: Vec<[u64; 7]> = a.iter().map(key).collect();
    let mut right: Vec<[u64; 7]> = b.iter().map(key).collect();
    left.sort_unstable();
    right.sort_unstable();
    left == right
}

/// The box round a shape's contours, in pixels (edges are in twips).
fn shape_bounds(contours: &[Contour]) -> Option<(f64, f64, f64, f64)> {
    let mut bounds: Option<(f64, f64, f64, f64)> = None;
    let mut add = |(x, y): edges::Point| {
        let (x, y) = (x / 20.0, y / 20.0);
        bounds = Some(match bounds {
            None => (x, y, x, y),
            Some((a, b, c, d)) => (a.min(x), b.min(y), c.max(x), d.max(y)),
        });
    };
    for contour in contours {
        for segment in &contour.segments {
            match *segment {
                Segment::Line { from, to } => {
                    add(from);
                    add(to);
                }
                Segment::Quad { from, ctrl, to } => {
                    add(from);
                    add(ctrl);
                    add(to);
                }
            }
        }
    }
    bounds
}
