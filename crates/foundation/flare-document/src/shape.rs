use std::borrow::Cow;
use std::sync::Arc;

use flare_core::{DocumentPoint, Rgba8, ShapeId};
use thiserror::Error;

use crate::primitive::Primitive;
use crate::text::TextSource;
use crate::warp::{Warp, warp_path};
use crate::width::{WidthProfile, variable_outline};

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
    /// The stroke's width points, when it varies along its length (Animate's Width tool). Only
    /// meaningful with a stroke; a uniform stroke has none, so this is `None` for it.
    width: Option<Box<WidthProfile>>,
    /// The parameters a Rectangle or Oval Primitive was drawn with. Live only while the outline
    /// still is the one they draw (see `primitive`); an edited outline leaves them unused.
    pub(crate) primitive: Option<Box<Primitive>>,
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
            width: None,
            primitive: None,
        })
    }

    /// This shape's stroke varying in width by `profile`.
    #[must_use]
    pub fn with_width(mut self, profile: WidthProfile) -> Self {
        self.width = Some(Box::new(profile));
        self
    }

    /// This shape's stroke at one width, as a uniform stroke has it.
    #[must_use]
    pub fn without_width(mut self) -> Self {
        self.width = None;
        self
    }

    /// The width points of this shape's stroke, when it varies along its length.
    pub fn width(&self) -> Option<&WidthProfile> {
        self.width.as_deref()
    }

    /// The outline a variable-width stroke is drawn as, in the shape's own units, filled in the
    /// stroke's color. `None` when the stroke is uniform or its outline is too large to make; the
    /// stroke is then drawn at its nominal width.
    pub fn width_outline(&self) -> Option<Vec<PathSegment>> {
        self.width_outline_of(&self.drawn_path())
    }

    /// [`width_outline`](Self::width_outline) for a `path` the caller has already drawn (its
    /// `drawn_path`), so the outline is not bent twice.
    pub fn width_outline_of(&self, path: &[PathSegment]) -> Option<Vec<PathSegment>> {
        let stroke = self.stroke?;
        let profile = self.width()?;
        variable_outline(
            path,
            stroke.width() / 2.0,
            profile,
            stroke.cap() != Cap::Butt,
        )
    }

    /// The shape as a format without varying strokes must hold it: a varying stroke on a shape with
    /// no fill of its own becomes its outline, filled in the stroke's colour and opacity, with no
    /// stroke. Any other shape is borrowed as it is, and keeps its nominal width (which the export
    /// reports).
    pub fn outlined_for_export(&self) -> std::borrow::Cow<'_, Shape> {
        // A shape with its own fill as well cannot be one fill here, so it keeps its stroke.
        let (Some(stroke), Some(outline)) = (self.stroke, self.width_outline()) else {
            return std::borrow::Cow::Borrowed(self);
        };
        if !self.fill_is_invisible() {
            return std::borrow::Cow::Borrowed(self);
        }
        let c = stroke.color();
        let alpha = (f64::from(c.a) * stroke.opacity().clamp(0.0, 1.0)).round() as u8;
        let fill = flare_core::Rgba8::new(c.r, c.g, c.b, alpha);
        match Shape::new(self.id, outline, fill) {
            Ok(shape) => std::borrow::Cow::Owned(shape),
            Err(_) => std::borrow::Cow::Borrowed(self),
        }
    }

    /// How far the stroke can reach from its path, in the shape's own units: its nominal half-width
    /// at the widest a width profile makes it. Picking and bounds use this, as a superset.
    pub fn stroke_reach(&self) -> f64 {
        let Some(stroke) = self.stroke else {
            return 0.0;
        };
        let widest = self
            .width()
            .map_or(1.0, |p| f64::from(p.max_factor()).max(1.0));
        stroke.width() / 2.0 * widest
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
        if stroke.is_none() {
            self.width = None;
        }
        self.stroke = stroke;
        self
    }

    /// Carries `other`'s stroke and gradient over to this shape (a rebuilt or copied one), and
    /// whether it is merged drawing, which a move or an edit does not change.
    #[must_use]
    pub fn painted_like(mut self, other: &Shape) -> Self {
        self.stroke = other.stroke;
        self.width = other.width.clone();
        self.gradient = other.gradient.clone();
        self.bitmap = other.bitmap.clone();
        self.merged = other.merged;
        // The parameters only count while the outline still draws them, so a rebuilt outline
        // that no longer does is an ordinary shape without any change here.
        self.primitive = other.primitive.clone();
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
