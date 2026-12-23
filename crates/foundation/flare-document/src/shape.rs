use std::borrow::Cow;
use std::sync::Arc;

use flare_core::{DocumentPoint, Rgba8, ShapeId};
use thiserror::Error;

use crate::text::TextSource;
use crate::warp::{Warp, warp_path};

/// Upper bound on segments per shape; imports and edits cannot exceed it.
pub const MAX_SEGMENTS: usize = 1_000_000;

/// One drawing command in document space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathSegment {
    MoveTo(DocumentPoint),
    LineTo(DocumentPoint),
    CubicTo(DocumentPoint, DocumentPoint, DocumentPoint),
    Close,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ShapeError {
    #[error("a shape needs at least one segment")]
    Empty,
    #[error("a shape path must start with MoveTo")]
    MustStartWithMove,
    #[error("a shape cannot have more than {MAX_SEGMENTS} segments")]
    TooManySegments,
    #[error("drawing commands other than MoveTo need a current point")]
    NoCurrentPoint,
    #[error("stroke width must be finite and between 0 (exclusive) and {MAX_STROKE_WIDTH}")]
    InvalidStrokeWidth,
}

/// Upper bound on stroke width in document units.
pub const MAX_STROKE_WIDTH: f64 = 10_000.0;

pub use crate::bitmap_fill::{BitmapFill, BitmapFillError};
use crate::gradient::MIN_GRADIENT_STOPS;
pub use crate::gradient::{Gradient, GradientError, GradientKind, GradientStop, Spread};
pub use crate::stroke::{Cap, Join, Stroke};

/// A filled vector shape. Points are already validated finite by `DocumentPoint`.
#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    id: ShapeId,
    /// Shared, so copying a shape (every edit and every undo snapshot does) copies no points.
    path: Arc<[PathSegment]>,
    fill: Rgba8,
    /// When present it is painted instead of the solid `fill`.
    gradient: Option<Box<Gradient>>,
    /// Painted instead of the gradient and the solid `fill` when present.
    bitmap: Option<Box<BitmapFill>>,
    stroke: Option<Stroke>,
    /// For text: the words and font the path was made from. The path is a copy of them.
    text: Option<Arc<TextSource>>,
    /// Part of the layer's merged drawing (Animate's Merge Drawing), which later shapes drawn
    /// that way cut and join, rather than a drawing object of its own. Off for everything made
    /// before Merge Drawing existed.
    merged: bool,
    /// Asset Warp's pins over this outline, when it is bent. The path stays as drawn; the warp is
    /// applied when the shape is drawn.
    warp: Option<Box<Warp>>,
}

impl Shape {
    pub fn new(id: ShapeId, path: Vec<PathSegment>, fill: Rgba8) -> Result<Self, ShapeError> {
        if path.is_empty() {
            return Err(ShapeError::Empty);
        }
        if path.len() > MAX_SEGMENTS {
            return Err(ShapeError::TooManySegments);
        }
        if !matches!(path[0], PathSegment::MoveTo(_)) {
            return Err(ShapeError::MustStartWithMove);
        }
        // After Close the current point is gone until the next MoveTo.
        let mut has_current = false;
        for segment in &path {
            match segment {
                PathSegment::MoveTo(_) => has_current = true,
                PathSegment::Close => has_current = false,
                PathSegment::LineTo(_) | PathSegment::CubicTo(..) if !has_current => {
                    return Err(ShapeError::NoCurrentPoint);
                }
                _ => {}
            }
        }
        Ok(Self {
            id,
            path: path.into(),
            fill,
            gradient: None,
            bitmap: None,
            stroke: None,
            text: None,
            merged: false,
            warp: None,
        })
    }

    /// This shape bent by `warp`, or straight again with an empty one.
    #[must_use]
    pub fn with_warp(mut self, warp: Warp) -> Self {
        self.warp = (!warp.is_empty()).then(|| Box::new(warp));
        self
    }

    /// The pins over this shape, when Asset Warp has bent it.
    pub fn warp(&self) -> Option<&Warp> {
        self.warp.as_deref()
    }

    /// The outline as it is drawn: bent through the Asset Warp pins when it has them and can be
    /// bent, otherwise the path as it was made.
    pub fn drawn_path(&self) -> Cow<'_, [PathSegment]> {
        match self.warp().and_then(|warp| warp_path(warp, &self.path[..])) {
            Some(bent) => Cow::Owned(bent),
            None => Cow::Borrowed(&self.path[..]),
        }
    }

    /// This shape as part of the layer's merged drawing, or as a drawing object of its own.
    #[must_use]
    pub fn merged(mut self, merged: bool) -> Self {
        self.merged = merged;
        self
    }

    /// Whether this shape is part of the layer's merged drawing, not a drawing object.
    pub fn is_merged(&self) -> bool {
        self.merged
    }

    /// Adds an outline. A transparent fill with a stroke gives an outline-only shape.
    #[must_use]
    pub fn with_stroke(mut self, stroke: Stroke) -> Self {
        self.stroke = Some(stroke);
        self
    }

    /// This shape with a different solid fill; a gradient is dropped, since the new color is
    /// what should show.
    #[must_use]
    pub fn with_fill(mut self, fill: Rgba8) -> Self {
        self.fill = fill;
        self.gradient = None;
        self.bitmap = None;
        self
    }

    /// This shape with a different solid colour kept under its paint: a gradient or a picture is
    /// still painted, and the colour is only what a format without them shows.
    #[must_use]
    pub fn with_fallback_fill(mut self, fill: Rgba8) -> Self {
        self.fill = fill;
        self
    }

    /// This shape with its outline replaced, or removed with `None`.
    #[must_use]
    pub fn restroked(mut self, stroke: Option<Stroke>) -> Self {
        self.stroke = stroke;
        self
    }

    /// Carries `other`'s stroke and gradient over to this shape (a rebuilt or copied one), and
    /// whether it is merged drawing, which a move or an edit does not change.
    #[must_use]
    pub fn painted_like(mut self, other: &Shape) -> Self {
        self.stroke = other.stroke;
        self.gradient = other.gradient.clone();
        self.bitmap = other.bitmap.clone();
        self.merged = other.merged;
        self
    }

    /// Marks this shape as the outline of `text`, so it can be edited as text again. The caller
    /// keeps the path and the source in step.
    #[must_use]
    pub fn with_text(mut self, text: TextSource) -> Self {
        self.text = Some(Arc::new(text));
        self
    }

    /// Carries `other`'s text source over to this shape (a copy with the same outline).
    #[must_use]
    pub fn text_like(mut self, other: &Shape) -> Self {
        self.text = other.text.clone();
        self
    }

    /// This shape as plain outlines: the letters stay, the words are forgotten.
    #[must_use]
    pub fn without_text(mut self) -> Self {
        self.text = None;
        self
    }

    pub fn text(&self) -> Option<&TextSource> {
        self.text.as_deref()
    }

    /// Paints the fill with `gradient`; the solid fill color is kept as the fallback. A bitmap
    /// fill is replaced.
    #[must_use]
    pub fn with_gradient(mut self, gradient: Gradient) -> Self {
        self.gradient = Some(Box::new(gradient));
        self.bitmap = None;
        self
    }

    /// Paints the fill with a library bitmap; a gradient is replaced, and the solid fill color
    /// stays as the fallback.
    #[must_use]
    pub fn with_bitmap_fill(mut self, bitmap: BitmapFill) -> Self {
        self.bitmap = Some(Box::new(bitmap));
        self.gradient = None;
        self
    }

    /// Axis-aligned rectangle, the simplest closed shape.
    pub fn rect(id: ShapeId, x: f64, y: f64, w: f64, h: f64, fill: Rgba8) -> Option<Self> {
        let point = |x, y| DocumentPoint::new(x, y).ok();
        let path = vec![
            PathSegment::MoveTo(point(x, y)?),
            PathSegment::LineTo(point(x + w, y)?),
            PathSegment::LineTo(point(x + w, y + h)?),
            PathSegment::LineTo(point(x, y + h)?),
            PathSegment::Close,
        ];
        Self::new(id, path, fill).ok()
    }

    /// A rectangle with rounded corners of radius `r` (clamped to half the shorter side), as
    /// four straight edges and four cubic corners.
    pub fn rounded_rect(
        id: ShapeId,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        r: f64,
        fill: Rgba8,
    ) -> Option<Self> {
        let r = r.clamp(0.0, w.min(h) / 2.0);
        if r <= 0.0 {
            return Self::rect(id, x, y, w, h, fill);
        }
        // Control-point distance that makes a cubic follow a quarter circle closely.
        const K: f64 = 0.552_284_749_830_793_4;
        let k = r * (1.0 - K);
        let p = |x, y| DocumentPoint::new(x, y).ok();
        let (x2, y2) = (x + w, y + h);
        let path = vec![
            PathSegment::MoveTo(p(x + r, y)?),
            PathSegment::LineTo(p(x2 - r, y)?),
            PathSegment::CubicTo(p(x2 - k, y)?, p(x2, y + k)?, p(x2, y + r)?),
            PathSegment::LineTo(p(x2, y2 - r)?),
            PathSegment::CubicTo(p(x2, y2 - k)?, p(x2 - k, y2)?, p(x2 - r, y2)?),
            PathSegment::LineTo(p(x + r, y2)?),
            PathSegment::CubicTo(p(x + k, y2)?, p(x, y2 - k)?, p(x, y2 - r)?),
            PathSegment::LineTo(p(x, y + r)?),
            PathSegment::CubicTo(p(x, y + k)?, p(x + k, y)?, p(x + r, y)?),
            PathSegment::Close,
        ];
        Self::new(id, path, fill).ok()
    }

    /// A regular polygon with `sides` corners (3 to 64), or a star with `sides` points when
    /// `inner` is `Some(ratio)`, the inner radius as a fraction of `radius`. The first corner is
    /// at `rotation` radians clockwise from straight up.
    pub fn polygon(
        id: ShapeId,
        center: (f64, f64),
        radius: f64,
        sides: u32,
        rotation: f64,
        inner: Option<f64>,
        fill: Rgba8,
    ) -> Option<Self> {
        if !(3..=64).contains(&sides) || !radius.is_finite() || radius <= 0.0 {
            return None;
        }
        let inner = inner.map(|ratio| ratio.clamp(0.05, 0.95) * radius);
        let corners = if inner.is_some() { sides * 2 } else { sides };
        let step = std::f64::consts::TAU / f64::from(corners);
        let mut path = Vec::with_capacity(corners as usize + 2);
        for i in 0..corners {
            let r = match inner {
                Some(inner) if i % 2 == 1 => inner,
                _ => radius,
            };
            let angle = rotation + step * f64::from(i);
            // Angle zero points up; the stage's y axis points down.
            let point =
                DocumentPoint::new(center.0 + r * angle.sin(), center.1 - r * angle.cos()).ok()?;
            path.push(if i == 0 {
                PathSegment::MoveTo(point)
            } else {
                PathSegment::LineTo(point)
            });
        }
        path.push(PathSegment::Close);
        Self::new(id, path, fill).ok()
    }

    /// Ellipse centered at (`cx`, `cy`) with radii `rx` and `ry`, as four cubic arcs.
    pub fn ellipse(id: ShapeId, cx: f64, cy: f64, rx: f64, ry: f64, fill: Rgba8) -> Option<Self> {
        // Control-point distance that makes four cubics approximate a circle closely.
        const K: f64 = 0.552_284_749_830_793_4;
        let p = |x, y| DocumentPoint::new(x, y).ok();
        let (kx, ky) = (K * rx, K * ry);
        let path = vec![
            PathSegment::MoveTo(p(cx + rx, cy)?),
            PathSegment::CubicTo(p(cx + rx, cy + ky)?, p(cx + kx, cy + ry)?, p(cx, cy + ry)?),
            PathSegment::CubicTo(p(cx - kx, cy + ry)?, p(cx - rx, cy + ky)?, p(cx - rx, cy)?),
            PathSegment::CubicTo(p(cx - rx, cy - ky)?, p(cx - kx, cy - ry)?, p(cx, cy - ry)?),
            PathSegment::CubicTo(p(cx + kx, cy - ry)?, p(cx + rx, cy - ky)?, p(cx + rx, cy)?),
            PathSegment::Close,
        ];
        Self::new(id, path, fill).ok()
    }

    /// An open two-point line. It has no fill, so the stroke is what you see.
    pub fn line(id: ShapeId, from: (f64, f64), to: (f64, f64), stroke: Stroke) -> Option<Self> {
        let p = |(x, y): (f64, f64)| DocumentPoint::new(x, y).ok();
        let path = vec![PathSegment::MoveTo(p(from)?), PathSegment::LineTo(p(to)?)];
        Some(
            Self::new(id, path, Rgba8::TRANSPARENT)
                .ok()?
                .with_stroke(stroke),
        )
    }

    pub fn id(&self) -> ShapeId {
        self.id
    }

    pub fn path(&self) -> &[PathSegment] {
        &self.path
    }

    pub fn fill(&self) -> Rgba8 {
        self.fill
    }

    pub fn stroke(&self) -> Option<Stroke> {
        self.stroke
    }

    /// The gradient, a cheap copy (its stops are shared).
    pub fn gradient(&self) -> Option<Gradient> {
        self.gradient.as_deref().cloned()
    }

    pub fn bitmap_fill(&self) -> Option<BitmapFill> {
        self.bitmap.as_deref().copied()
    }

    /// Whether this fill is more than an older project file can hold: a radial gradient, more
    /// than two stops, a spread other than pad, or a bitmap fill.
    pub fn needs_newer_fill(&self) -> bool {
        self.bitmap.is_some()
            || self.gradient.as_ref().is_some_and(|g| {
                g.kind() == GradientKind::Radial
                    || g.spread() != Spread::Pad
                    || g.stops().len() > MIN_GRADIENT_STOPS
            })
    }

    /// The fill as one color, for formats without gradients or pictures: the solid fill, or the
    /// average of a gradient's first and last colors.
    pub fn flat_fill(&self) -> Rgba8 {
        match &self.gradient {
            Some(g) => {
                let mean = |a: u8, b: u8| (u16::from(a) + u16::from(b)).div_ceil(2) as u8;
                let (s, e) = (g.start(), g.end());
                Rgba8::new(
                    mean(s.r, e.r),
                    mean(s.g, e.g),
                    mean(s.b, e.b),
                    mean(s.a, e.a),
                )
            }
            None => self.fill,
        }
    }

    /// Whether the fill paints nothing (a transparent solid fill and no visible gradient). A
    /// bitmap fill always paints something, as far as this checks.
    pub fn fill_is_invisible(&self) -> bool {
        if self.bitmap.is_some() {
            return false;
        }
        match &self.gradient {
            Some(gradient) => gradient.is_invisible(),
            None => self.fill.a == 0,
        }
    }
}

#[cfg(test)]
mod tests;
