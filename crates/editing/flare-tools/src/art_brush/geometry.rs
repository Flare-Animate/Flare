//! The geometry of an art brush: the line's length and the point and direction at each distance
//! along it, the artwork's bounds, and the bending of the artwork's shapes along the line.

use flare_core::{DocumentPoint, Rgba8};
use flare_document::{Content, Layer, PathSegment, Shape, flatten_outline};
use glamx::DVec2;

use super::{ArtRefusal, bent};

/// A line as a polyline with its arc length at each point.
pub(super) struct Centreline {
    points: Vec<DVec2>,
    /// The distance along the line at each point; `cumulative[0]` is 0.
    cumulative: Vec<f64>,
}

impl Centreline {
    /// The line through `points` (repeated points are dropped); `None` when it has no length.
    pub(super) fn new(points: &[DVec2]) -> Option<Centreline> {
        let mut kept: Vec<DVec2> = Vec::with_capacity(points.len());
        for &p in points {
            if kept.last().is_none_or(|last| (*last - p).length() > 1e-9) {
                kept.push(p);
            }
        }
        if kept.len() < 2 {
            return None;
        }
        let mut cumulative = Vec::with_capacity(kept.len());
        let mut total = 0.0;
        cumulative.push(0.0);
        for pair in kept.windows(2) {
            total += (pair[1] - pair[0]).length();
            cumulative.push(total);
        }
        Some(Centreline {
            points: kept,
            cumulative,
        })
    }

    /// The line's length.
    pub(super) fn length(&self) -> f64 {
        self.cumulative.last().copied().unwrap_or(0.0)
    }

    /// The point `s` along the line (clamped to its ends) and the unit direction there.
    pub(super) fn at(&self, s: f64) -> (DVec2, DVec2) {
        let s = s.clamp(0.0, self.length());
        let i = self
            .cumulative
            .partition_point(|&c| c <= s)
            .clamp(1, self.points.len() - 1)
            - 1;
        let (a, b) = (self.points[i], self.points[i + 1]);
        let span = self.cumulative[i + 1] - self.cumulative[i];
        let t = if span > 0.0 {
            ((s - self.cumulative[i]) / span).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let direction = (b - a).normalize_or_zero();
        (a + (b - a) * t, direction)
    }
}

/// The artwork of a symbol: its shapes, and the box they fill.
pub(super) struct Source {
    shapes: Vec<Shape>,
    min: DVec2,
    max: DVec2,
}

impl Source {
    /// The shapes in each layer's first keyframe, with their bounds. A symbol with no shapes, or
    /// with no width or height, cannot be laid along a line.
    pub(super) fn of(layers: &[Layer]) -> Result<Source, ArtRefusal> {
        let mut shapes = Vec::new();
        for layer in layers {
            let Some(span) = layer.spans().first() else {
                continue;
            };
            for element in span.elements() {
                if let Content::Shape(shape) = element {
                    shapes.push(shape.clone());
                }
            }
        }
        if shapes.is_empty() {
            return Err(ArtRefusal::NoArtwork);
        }
        let (mut min, mut max) = (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY));
        for shape in &shapes {
            for segment in shape.path() {
                for p in points_of(segment) {
                    min = min.min(p);
                    max = max.max(p);
                }
            }
        }
        let size = max - min;
        if !(size.x.is_finite() && size.y.is_finite()) || size.x <= 1e-9 || size.y <= 1e-9 {
            return Err(ArtRefusal::FlatArtwork);
        }
        Ok(Source { shapes, min, max })
    }

    pub(super) fn width(&self) -> f64 {
        self.max.x - self.min.x
    }

    pub(super) fn height(&self) -> f64 {
        self.max.y - self.min.y
    }

    pub(super) fn centre(&self) -> DVec2 {
        (self.min + self.max) * 0.5
    }

    /// The artwork bent along `line`: each point at the same fraction of the artwork's width is at
    /// the same fraction of the line, and as far from the line as it is from the artwork's middle,
    /// at `scale` stage units to a unit. Curves are written as the straight pieces they are
    /// flattened to; a shape keeps only its solid colour.
    pub(super) fn stretch(&self, line: &Centreline, scale: f64) -> Result<Vec<Shape>, ArtRefusal> {
        let mut out = Vec::with_capacity(self.shapes.len());
        for shape in &self.shapes {
            let lines = flatten_outline(shape.path()).map_err(|_| ArtRefusal::TooComplex)?;
            let fill: Rgba8 = shape.flat_fill();
            for polyline in lines {
                let mut segments = Vec::with_capacity(polyline.points.len() + 1);
                for (i, p) in polyline.points.iter().enumerate() {
                    let q = self.bend(*p, line, scale);
                    let point = DocumentPoint::new(q.x, q.y).map_err(|_| ArtRefusal::TooComplex)?;
                    segments.push(if i == 0 {
                        PathSegment::MoveTo(point)
                    } else {
                        PathSegment::LineTo(point)
                    });
                }
                if polyline.closed {
                    segments.push(PathSegment::Close);
                }
                if segments.len() >= 2 {
                    out.push(bent(segments, fill)?);
                }
            }
        }
        Ok(out)
    }

    /// Where artwork point `p` goes: along the line by its position across the artwork's width,
    /// and across the line by its height from the artwork's middle.
    fn bend(&self, p: DVec2, line: &Centreline, scale: f64) -> DVec2 {
        let along = ((p.x - self.min.x) / self.width()).clamp(0.0, 1.0) * line.length();
        let (at, direction) = line.at(along);
        let normal = DVec2::new(-direction.y, direction.x);
        at + normal * ((p.y - self.centre().y) * scale)
    }
}

/// The points a segment is drawn through, its control points included (for the bounds).
fn points_of(segment: &PathSegment) -> Vec<DVec2> {
    match segment {
        PathSegment::MoveTo(p) | PathSegment::LineTo(p) => vec![p.as_vec()],
        PathSegment::CubicTo(a, b, p) => vec![a.as_vec(), b.as_vec(), p.as_vec()],
        PathSegment::Close => Vec::new(),
    }
}
