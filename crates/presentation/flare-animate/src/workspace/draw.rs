//! Undo, redo and committing drawn shapes.

use egui::Pos2;
use flare_core::{Rgba8, ShapeId};
use flare_document::{Shape, Stroke as ShapeStroke};

use super::*;

impl Workspace {
    // ---- editing ---------------------------------------------------------------------

    pub fn undo(&mut self) {
        if self.active_mut().undo() {
            self.set_frame(self.frame);
            self.validate_selection();
        }
    }

    pub fn redo(&mut self) {
        if self.active_mut().redo() {
            self.set_frame(self.frame);
            self.validate_selection();
        }
    }

    /// Commits a rectangle as one undo step: it joins the active layer's keyframe.
    pub fn commit_rectangle(&mut self, a: Pos2, b: Pos2) {
        self.commit_shape(Tool::Rectangle, a, b);
    }

    /// Commits the dragged shape for a drawing tool as one undo step: it joins the keyframe of
    /// the active layer at the playhead. Lines need a stroke, so they use the stroke settings even when
    /// the Outline checkbox is off.
    pub(super) fn commit_shape(&mut self, tool: Tool, a: Pos2, b: Pos2) {
        let (x0, x1) = (a.x.min(b.x), a.x.max(b.x));
        let (y0, y1) = (a.y.min(b.y), a.y.max(b.y));
        let (w, h) = (f64::from(x1 - x0), f64::from(y1 - y0));
        let too_small = match tool {
            Tool::Line | Tool::PolyStar => (b - a).length() < 1.0,
            _ => w < 1.0 || h < 1.0,
        };
        if too_small {
            return; // a click, not a drag
        }
        if self.document().scenes().is_empty() {
            let message = tr!(self, "tools-no-scene");
            self.report(message);
            return;
        }
        let rectangle_name = tr!(self, "tools-layer-rectangle");
        let (fill, stroke) = (self.paint_fill(), self.paint_stroke());
        let id = ShapeId::new();
        let (x0, y0) = (f64::from(x0), f64::from(y0));
        let (shape, name) = match tool {
            Tool::Rectangle => (
                Shape::rounded_rect(id, x0, y0, w, h, f64::from(self.rect_radius), fill),
                rectangle_name,
            ),
            Tool::PolyStar => {
                let radius = f64::from((b - a).length());
                // The first corner points where the drag went.
                let rotation = f64::from((b.x - a.x).atan2(a.y - b.y));
                let inner = self.poly_star.then_some(f64::from(self.poly_inner));
                let center = (f64::from(a.x), f64::from(a.y));
                let name = self.tr(if self.poly_star {
                    "tools-layer-star"
                } else {
                    "tools-layer-polygon"
                });
                (
                    Shape::polygon(id, center, radius, self.poly_sides, rotation, inner, fill),
                    name,
                )
            }
            Tool::Ellipse => (
                Shape::ellipse(id, x0 + w / 2.0, y0 + h / 2.0, w / 2.0, h / 2.0, fill),
                tr!(self, "tools-layer-ellipse"),
            ),
            // A primitive is drawn as its own parameters draw it; its corners and angles stay
            // editable by the handles and in Properties.
            Tool::RectanglePrimitive => {
                let primitive = flare_document::Primitive::Rect {
                    w,
                    h,
                    radii: [f64::from(self.rect_radius); 4],
                };
                match self.primitive_shape(primitive, x0, y0, fill) {
                    Some(shape) => (Some(shape), rectangle_name),
                    None => return,
                }
            }
            Tool::OvalPrimitive => {
                let primitive = flare_document::Primitive::Oval {
                    w,
                    h,
                    start: 0.0,
                    end: 0.0,
                    inner: 0.0,
                    closed: true,
                };
                match self.primitive_shape(primitive, x0, y0, fill) {
                    Some(shape) => (Some(shape), tr!(self, "tools-layer-oval-primitive")),
                    None => return,
                }
            }
            Tool::Line => {
                let from = (f64::from(a.x), f64::from(a.y));
                let to = (f64::from(b.x), f64::from(b.y));
                match &stroke {
                    Ok(stroke) => (
                        Shape::line(id, from, to, *stroke),
                        tr!(self, "tools-layer-line"),
                    ),
                    Err(error) => return self.report(error.to_string()),
                }
            }
            _ => return,
        };
        let Some(mut shape) = shape else {
            let message = tr!(self, "tools-not-finite");
            self.report(message);
            return;
        };
        if tool != Tool::Line {
            let Some(painted) = self.painted(shape, (x0, y0, w, h)) else {
                return;
            };
            shape = painted;
        }
        self.draw_shape(shape, &name);
        if self.status.is_none() {
            self.settle_committed_shape(tool, a, b);
        }
    }

    /// `primitive` drawn in the box at (`x0`, `y0`) in `fill`, as a drawing object of its own; its
    /// outline is then painted as the stroke and gradient in hand have it. `None`, said in the
    /// status line, when it cannot be drawn.
    pub(super) fn primitive_shape(
        &mut self,
        primitive: flare_document::Primitive,
        x0: f64,
        y0: f64,
        fill: Rgba8,
    ) -> Option<Shape> {
        let paint = flare_tools::shape_tools::Paint { fill, stroke: None };
        match flare_tools::primitive::draw(primitive, x0, y0, &paint) {
            Ok(shape) => Some(shape),
            Err(error) => {
                self.report(error.to_string());
                None
            }
        }
    }

    /// The fill color in hand, as the document keeps colors.
    pub(super) fn paint_fill(&self) -> Rgba8 {
        let c = self.paint.fill.to_array();
        Rgba8::new(c[0], c[1], c[2], c[3])
    }

    /// The kind of gradient the paint controls choose.
    pub(super) fn paint_gradient_kind(&self) -> flare_document::GradientKind {
        if self.paint.gradient_radial {
            flare_document::GradientKind::Radial
        } else {
            flare_document::GradientKind::Linear
        }
    }

    /// The stops of the gradient the paint controls describe: the fill color at the start, the
    /// inner stops, and the To color at the end.
    pub(super) fn paint_stops(&self) -> Vec<flare_document::GradientStop> {
        super::fill_stops::model(
            self.paint.fill,
            &self.paint.gradient_inner,
            self.paint.gradient_end,
        )
    }

    /// The stroke in hand: its color, width, caps, joins and pattern.
    pub(super) fn paint_stroke(&self) -> Result<ShapeStroke, flare_document::ShapeError> {
        let c = self.paint.stroke_color.to_array();
        ShapeStroke::new(
            f64::from(self.paint.stroke_width),
            Rgba8::new(c[0], c[1], c[2], c[3]),
        )
        .map(|stroke| {
            stroke
                .with_cap(self.paint.stroke_cap)
                .with_join(self.paint.stroke_join)
                .with_style(self.paint.stroke_style)
        })
    }

    /// `shape`, filling the box at `(x, y)` `w` by `h`, given the gradient and the outline in
    /// hand when they are on; `None`, said in the status line, when either cannot be made.
    pub(super) fn painted(
        &mut self,
        mut shape: Shape,
        (x0, y0, w, h): (f64, f64, f64, f64),
    ) -> Option<Shape> {
        if self.paint.picture_new {
            let spec = self.new_shape_picture(x0, y0);
            let Some(spec) = spec else {
                let message = tr!(self, "tools-picture-needed");
                self.report(message);
                return None;
            };
            match flare_tools::paint::painted_shape(self.document(), &shape, &spec) {
                Ok(painted) => shape = painted,
                Err(error) => {
                    self.report(error.to_string());
                    return None;
                }
            }
        } else if self.paint.gradient_enabled {
            if !self.paint.gradient_radial && self.paint.gradient_angle != 0.0 {
                // An angle lays the linear gradient across the box at that angle, as Apply
                // gradient does for a selected shape.
                let spec = flare_tools::paint::FillSpec::AngledGradient {
                    degrees: f64::from(self.paint.gradient_angle),
                    length_percent: 100.0,
                    spread: self.paint.gradient_spread,
                    stops: self.paint_stops(),
                };
                match flare_tools::paint::painted_shape(self.document(), &shape, &spec) {
                    Ok(painted) => shape = painted,
                    Err(error) => {
                        self.report(error.to_string());
                        return None;
                    }
                }
            } else {
                let (from, to) = if self.paint.gradient_radial {
                    // Radial: from the middle out to the right-hand side of the box.
                    let (cx, cy) = (x0 + w / 2.0, y0 + h / 2.0);
                    ((cx, cy), (x0 + w, cy))
                } else if self.paint.gradient_vertical {
                    ((x0, y0), (x0, y0 + h))
                } else {
                    ((x0, y0), (x0 + w, y0))
                };
                let point = |(x, y): (f64, f64)| flare_core::DocumentPoint::new(x, y).ok();
                let kind = self.paint_gradient_kind();
                let stops = self.paint_stops();
                let gradient = point(from).zip(point(to)).and_then(|(from, to)| {
                    flare_document::Gradient::new(
                        kind,
                        from,
                        to,
                        self.paint.gradient_spread,
                        &stops,
                    )
                    .ok()
                });
                match gradient {
                    Some(gradient) => shape = shape.with_gradient(gradient),
                    None => {
                        let message = tr!(self, "tools-gradient-size");
                        self.report(message);
                        return None;
                    }
                }
            }
        }
        if self.paint.stroke_enabled {
            match self.paint_stroke() {
                Ok(stroke) => shape = shape.with_stroke(stroke),
                Err(error) => {
                    self.report(error.to_string());
                    return None;
                }
            }
        }
        Some(shape)
    }

    /// The picture in hand as a fill for a new shape whose box starts at `(x, y)`, placed at its
    /// top-left corner as Apply picture places a selected shape's; `None` when no picture is chosen.
    fn new_shape_picture(&self, x: f64, y: f64) -> Option<flare_tools::paint::FillSpec> {
        let bitmap = self.paint.picture?;
        let placed = glamx::DAffine2::from_translation(glamx::DVec2::new(x, y));
        Some(flare_tools::paint::FillSpec::Bitmap {
            bitmap,
            transform: flare_core::Transform2D::new(placed).ok()?,
            tiled: self.paint.picture_tiled,
            smooth: self.paint.picture_smooth,
        })
    }

    /// Keeps what a geometry tool just committed on screen from the release until the stage
    /// picture shows it: the drag preview ends with the release, and the picture with the new
    /// shape comes a frame or more later, which showed as a flash.
    fn settle_committed_shape(&mut self, tool: Tool, a: Pos2, b: Pos2) {
        use super::stroke_preview::{PreviewStroke, SettleShape};
        let outline = (self.paint.stroke_enabled && self.paint.stroke_width > 0.0)
            .then_some((self.paint.stroke_width, self.paint.stroke_color));
        let rect = Rect::from_two_pos(a, b);
        match tool {
            Tool::Line if self.paint.stroke_color.a() == 255 => {
                let half = self.paint.stroke_width / 2.0;
                self.settle_geometry(
                    vec![PreviewStroke {
                        area: Vec::new(),
                        points: vec![a, b],
                        halves: vec![half, half],
                        color: self.paint.stroke_color,
                        sides: None,
                    }],
                    Vec::new(),
                );
            }
            Tool::Rectangle | Tool::RectanglePrimitive => self.settle_geometry(
                Vec::new(),
                vec![SettleShape::Rect {
                    rect,
                    radius: self.rect_radius,
                    fill: self.paint.fill,
                    outline,
                }],
            ),
            Tool::Ellipse | Tool::OvalPrimitive => self.settle_geometry(
                Vec::new(),
                vec![SettleShape::Ellipse {
                    center: rect.center(),
                    radius: rect.size() / 2.0,
                    fill: self.paint.fill,
                    outline,
                }],
            ),
            _ => {}
        }
    }
}
