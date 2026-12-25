//! Pointer gestures on the stage.

use egui::{Pos2, Rect};
use flare_tools::brush::BrushMode;
use flare_tools::free_transform::{Frame, Grab, handles};
use glamx::{DAffine2, DVec2};

use flare_input::PointerKind;

use super::*;

/// How far a line's end reaches for a point to join, in handle radii (two of them is 16 screen
/// points). A hand drawing end to end misses by more than a handle's width: at one radius, lines
/// meant to meet were left 10 to 20 points apart.
const LINE_JOIN_REACH: f32 = 2.0;

impl Workspace {
    #[cfg(test)]
    pub(super) fn begin_drag(&mut self, point: Pos2) {
        self.begin_drag_with(point, false);
    }

    pub(super) fn begin_drag_with(&mut self, point: Pos2, additive: bool) {
        self.drag_cancelled = false;
        let point = self.line_joint(point);
        // Drawing lets go of the selection, as Animate does, so its box is not left over the
        // new stroke (it looked like the stroke had become a rectangle's outline).
        if matches!(
            self.tool,
            Tool::Pencil
                | Tool::PaintBrush
                | Tool::Brush
                | Tool::Rectangle
                | Tool::Ellipse
                | Tool::RectanglePrimitive
                | Tool::OvalPrimitive
                | Tool::Line
                | Tool::PolyStar
        ) {
            self.selected = None;
            self.also_selected.clear();
        }
        // A handle of the selected primitive is taken before anything else under the pointer.
        if !additive && self.begin_primitive(point) {
            return;
        }
        let mode = match self.tool {
            Tool::Rectangle
            | Tool::Ellipse
            | Tool::RectanglePrimitive
            | Tool::OvalPrimitive
            | Tool::Line
            | Tool::PolyStar => Some(DragMode::Draw),
            // The pen builds a path point by point; see `pen_press`.
            Tool::Pen | Tool::Text => None,
            Tool::Hand
            | Tool::RotateView
            | Tool::Zoom
            | Tool::Eyedropper
            | Tool::Bucket
            | Tool::InkBottle
            | Tool::Eraser
            | Tool::Lasso
            | Tool::PolygonLasso
            | Tool::Polygon
            | Tool::MagicWand
            | Tool::Camera
            | Tool::Bone
            | Tool::Pencil
            | Tool::PaintBrush
            | Tool::Brush
            | Tool::Ruler
            | Tool::Mirror
            | Tool::Blur
            | Tool::Smudge => None,
            Tool::Subselection | Tool::ConvertAnchor => {
                if !additive && self.begin_hint_drag(point) {
                    return;
                }
                self.begin_anchor_drag(point);
                None
            }
            Tool::Magnet => {
                self.begin_magnet(point);
                None
            }
            Tool::AssetWarp => {
                self.begin_asset_warp(point);
                None
            }
            Tool::Width => {
                self.begin_width(point);
                None
            }
            Tool::Warp | Tool::BendLine => {
                self.begin_warp(point);
                None
            }
            Tool::GradientTransform => {
                self.begin_gradient_transform(point);
                None
            }
            // These two act on a click; see `anchor_click`.
            Tool::AddAnchor | Tool::DeleteAnchor => None,
            Tool::Select | Tool::FreeTransform => {
                // A shape hint's dot is held before anything else under the pointer.
                if !additive && self.begin_hint_drag(point) {
                    return;
                }
                // An open envelope or distortion takes its handles first.
                if self.begin_bend(point) {
                    return;
                }
                // Only the free transform tool has a frame to grab; the hover pointer asks the
                // same question, so it always shows what a press here does.
                if !additive && self.begin_pivot_drag(point) {
                    return;
                }
                let grabbed = if additive {
                    None
                } else {
                    self.transform_grab(point)
                };
                let mode = match grabbed {
                    Some((Grab::Scale(handle), _)) => Some(DragMode::Scale(handle)),
                    Some((Grab::Skew(handle), _)) => Some(DragMode::Skew(handle)),
                    Some((Grab::Rotate, _)) => Some(DragMode::Rotate),
                    Some((Grab::Move, _)) | None => None,
                };
                if let (Some(mode), Some((_, frame))) = (mode, grabbed) {
                    self.drag = Some(Drag {
                        frame,
                        mode,
                        start: point,
                        current: point,
                    });
                    return;
                }
                // Pressing on something already selected drags the whole selection; with Free
                // Transform so does pressing anywhere inside its frame, unless the press is on
                // another shape, which is picked instead.
                let inside_frame = matches!(grabbed, Some((Grab::Move, _)));
                let on_selection = !additive
                    && match self.pick(point) {
                        Some(hit) => self.selection_all().contains(&hit),
                        None => inside_frame,
                    };
                // An edge of merged drawing that is not selected is reshaped, not picked.
                if !on_selection
                    && !additive
                    && self.tool == Tool::Select
                    && self.begin_edge_bend(point)
                {
                    return;
                }
                if !on_selection {
                    // A press on empty stage starts a selection box; a click on it still lets
                    // go of the selection.
                    if self.pick(point).is_none() && !inside_frame {
                        if !additive {
                            self.clear_selection();
                        }
                        self.drag = Some(Drag {
                            frame: Frame::upright(Rect::NOTHING),
                            mode: DragMode::Marquee { additive },
                            start: point,
                            current: point,
                        });
                        return;
                    }
                    self.select_at(point, additive);
                }
                // Shift only edits the selection; it never starts a move.
                (!additive && self.selected.is_some()).then_some(DragMode::Move)
            }
        };
        self.drag = mode.map(|mode| Drag {
            frame: Frame::upright(Rect::NOTHING),
            mode,
            start: point,
            current: point,
        });
    }

    /// A click with one of the tools that act on a single shape: it changes that shape's paint,
    /// takes its color, or deletes it, as one undo step.
    pub(super) fn click_with_tool(&mut self, point: Pos2, shift: bool) {
        // A rubbing eraser rubs out a dot wherever it is clicked, over a shape or not.
        if self.eraser_rubs() {
            self.erase_dot(point);
            return;
        }
        if self.blend_kind().is_some() {
            return self.blend_dot(point);
        }
        match self.tool {
            Tool::Bucket | Tool::InkBottle => self.pour_paint(point),
            Tool::Eyedropper => self.take_paint(point, shift),
            // A vector eraser's box or loop takes nothing on a click.
            Tool::Eraser if self.vector_eraser().is_none() => {
                // Faucet: the shape goes from this frame only, and from the chosen layer only, as
                // rubbing out does.
                if let (Some(scene), Some(at)) = (self.scene_id(), self.faucet_hit(point)) {
                    let selected = self.selected_shape_ids();
                    let at_stage = glamx::DVec2::new(f64::from(point.x), f64::from(point.y));
                    let commands = flare_tools::eraser::faucet_part(
                        self.document(),
                        scene,
                        at,
                        self.frame,
                        at_stage,
                        &selected,
                    );
                    self.run_batch(commands, "paint");
                }
            }
            _ => {}
        }
    }

    /// The pressure and kind of the device drawing right now. A native pen source (the only one
    /// that works where the window system hands the pen over as a mouse) wins over the force the
    /// window reported for a touch; with neither it is a mouse, which counts as full pressure.
    pub(super) fn pointer_reading(&self, touch_force: Option<f32>) -> (f32, PointerKind) {
        self.pen_feed
            .reading()
            .or(touch_force)
            .map_or((1.0, PointerKind::Mouse), |pressure| {
                (pressure, PointerKind::Pen)
            })
    }

    /// Commits the pencil or brush stroke as one undo step. The pencil is a smoothed open path in
    /// the stroke color and width; the brush is a filled outline in the fill color whose width
    /// follows the pressure of the pen. A straight edge reduces the stroke to a line, and
    /// symmetry adds its mirror images, all in the same step.
    pub(super) fn finish_freehand(&mut self, scale: f32) {
        self.catch_up_freehand(scale);
        let samples = std::mem::take(&mut self.freehand);
        // On a raster layer the Brush and the Eraser work in pixels, as Blur and Smudge do.
        if self.blend_kind().is_some() {
            return self.blend_release(samples);
        }
        if self.tool == Tool::Eraser {
            if self.eraser_rubs() && !samples.is_empty() {
                self.finish_erase(samples);
            } else if self.vector_encloses() {
                self.finish_vector_area(&samples);
            }
            self.live_erase = None;
            return;
        }
        let strokes = self.stroke_set(samples);
        let tolerance = self.smoothing / scale.max(f32::EPSILON);
        if self.tool == Tool::PaintBrush && self.paint.art.kind.is_some() {
            return self.draw_art_strokes(strokes, f64::from(tolerance));
        }
        let mut shapes = Vec::new();
        let mut starts = Vec::new();
        for stroke in &strokes {
            let shape = match self.tool {
                Tool::Brush => self.brush_shape(stroke, f64::from(tolerance)),
                Tool::PaintBrush => self.paint_brush_shape(stroke, f64::from(tolerance)),
                _ => self.pencil_shape(stroke, tolerance),
            };
            match shape {
                Ok(Some(shape)) => {
                    shapes.push(shape);
                    starts.push(stroke.first().map_or(DVec2::ZERO, |s| DVec2::new(s.x, s.y)));
                }
                Ok(None) => {} // a click, not a drag
                Err(error) => return self.report(error),
            }
        }
        let name = self.tr(match self.tool {
            Tool::Brush => "msg-brush-stroke",
            Tool::PaintBrush => "msg-paint-brush-line",
            _ => "msg-pencil-line",
        });
        let preview = if shapes.is_empty() {
            Vec::new()
        } else {
            self.previews_of(&strokes, scale)
        };
        // Behind and Inside lay less than the stroke, so its preview is not held over the stage.
        let in_mode = self.tool == Tool::Brush && self.paint.brush_mode != BrushMode::Normal;
        if in_mode {
            let strokes = shapes.into_iter().zip(starts).collect();
            return self.draw_brush_strokes(strokes, &name);
        }
        self.draw_shapes(shapes, &name);
        if self.status.is_none() && !preview.is_empty() {
            self.settle(preview);
        }
    }

    /// Selects what the selection box from `start` to `end` takes in, as the lasso does: every
    /// element with its middle or a point of its outline inside. A box too small to see is a
    /// click, which selected nothing.
    fn finish_marquee(&mut self, start: Pos2, end: Pos2, additive: bool) {
        let rect = Rect::from_two_pos(start, end);
        if rect.width() < 1.0 && rect.height() < 1.0 {
            return;
        }
        self.lasso = vec![
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
        ];
        self.finish_lasso(additive);
    }

    /// Selects what the finished lasso loop encloses; with `additive` it adds to the selection.
    pub(super) fn finish_lasso(&mut self, additive: bool) {
        let polygon = std::mem::take(&mut self.lasso);
        if self.lasso_fill && self.tool == Tool::Lasso {
            self.fill_lasso(&polygon);
            return;
        }
        let Some(scene) = self.scene_id() else { return };
        let found = match self.multi_frame_range() {
            Some(r) => flare_tools::multi_frame::spans_in_polygon_range(
                self.document(),
                scene,
                r.from(),
                r.to(),
                self.multi_frame_layer(),
                &polygon,
            ),
            None => self.select_part_of_merged(scene, &polygon),
        };
        let all =
            flare_tools::lasso::freehand::selection_after(&self.selection_all(), found, additive);
        self.selected = all.first().copied();
        self.also_selected = all.into_iter().skip(1).collect();
    }

    pub(super) fn update_drag(&mut self, point: Pos2) {
        self.update_hint_drag(point);
        self.update_anchor_drag(point);
        self.update_pivot_drag(point);
        self.update_magnet(point);
        self.update_asset_warp(point);
        self.update_width(point);
        self.update_gradient_transform(point);
        self.update_edge_bend(point);
        self.update_warp(point);
        self.update_bend(point);
        self.update_primitive(point);
        self.update_gradient_transform(point);
        if let Some(drag) = &mut self.drag {
            drag.current = point;
        }
    }

    pub(super) fn end_drag(&mut self) {
        let cancelled = std::mem::take(&mut self.drag_cancelled);
        self.end_hint_drag(cancelled);
        self.end_anchor_drag(cancelled);
        self.end_pivot_drag(cancelled);
        self.end_magnet(cancelled);
        self.end_asset_warp(cancelled);
        self.end_width(cancelled);
        self.end_gradient_transform(cancelled);
        self.end_edge_bend(cancelled);
        self.end_warp(cancelled);
        self.end_bend(cancelled);
        self.end_primitive(cancelled);
        self.end_gradient_transform(cancelled);
        if let Some(drag) = self.drag.take()
            && !cancelled
        {
            if drag.mode == DragMode::Draw {
                self.commit_shape(self.tool, drag.start, self.draw_end(&drag));
            } else if let DragMode::Marquee { additive } = drag.mode {
                self.finish_marquee(drag.start, drag.current, additive);
            } else if let Some(edit) = self.drag_edit(&drag) {
                // The same edit the stage was drawn with while the drag was held.
                self.commit_drag_edit(edit);
            }
        }
        self.drag_preview.held = None;
    }

    /// Where the shape being dragged out ends: at the pointer, except that Shift holds a line to
    /// the nearest of the eight directions 45 degrees apart and a rectangle or oval to equal
    /// sides, a square or a circle. The preview and the commit both ask here, so what is let go
    /// is what was shown.
    pub(super) fn draw_end(&self, drag: &Drag) -> Pos2 {
        if !self.uniform_scale {
            return self.line_joint(drag.current);
        }
        match self.tool {
            Tool::Line => flare_tools::line::constrain(drag.start, drag.current),
            Tool::Rectangle | Tool::Ellipse | Tool::RectanglePrimitive | Tool::OvalPrimitive => {
                flare_tools::square::square(drag.start, drag.current)
            }
            _ => drag.current,
        }
    }

    /// With the Line tool, `point` moved onto the nearest point of merged drawing on the active
    /// layer within reach, so a line drawn from or to the end of another joins it there and the
    /// two move together when that end is dragged, as Animate's Snap to Objects joins them.
    /// Any other tool, or nothing in reach, leaves it where it is.
    pub(super) fn line_joint(&self, point: Pos2) -> Pos2 {
        self.line_joint_target(point).unwrap_or(point)
    }

    /// The point of merged drawing a line started or ended at `point` would join, if one is in
    /// reach and the Line tool is in hand. The stage rings it, so the join is seen before the
    /// press or the release.
    pub(super) fn line_joint_target(&self, point: Pos2) -> Option<Pos2> {
        if self.tool != Tool::Line {
            return None;
        }
        let at = glamx::DVec2::new(f64::from(point.x), f64::from(point.y));
        flare_tools::reshape::joint_near(
            self.document(),
            self.scene_id()?,
            self.frame,
            self.active_layer_id()?,
            at,
            f64::from(self.handle_radius * LINE_JOIN_REACH),
        )
        .or_else(|| {
            flare_tools::reshape::edge_at(
                self.document(),
                self.scene_id()?,
                self.frame,
                Some(self.active_layer_id()?),
                at,
                f64::from(self.handle_radius * LINE_JOIN_REACH),
            )
            .map(|edge| edge.point)
        })
        .map(|p| Pos2::new(p.x as f32, p.y as f32))
    }

    /// Escape, tool switches and focus loss cancel a gesture without committing it.
    pub(super) fn cancel_drag(&mut self) {
        self.timeline_grab = None;
        self.bone_drag = None;
        if self.cancel_hint_drag() {
            self.drag_cancelled = true;
        }
        self.lasso.clear();
        self.freehand.clear();
        self.steady_stroke = None;
        self.cancel_erase();
        self.cancel_blend();
        if self.anchor_drag.take().is_some()
            || self.pivot_drag.take().is_some()
            || self.cancel_magnet()
            || self.cancel_asset_warp()
            || self.cancel_width()
            || self.cancel_gradient_transform()
            || self.cancel_edge_bend()
            || self.cancel_warp()
            || self.cancel_bend()
        {
            self.drag_cancelled = true;
        }
        if self.drag.take().is_some() {
            self.drag_cancelled = true;
        }
    }

    /// The transform a rotate or skew drag stands for right now, if it stands for one.
    pub(super) fn drag_matrix(&self, drag: &Drag) -> Option<DAffine2> {
        match drag.mode {
            DragMode::Rotate => {
                let center = self.selection_pivot().unwrap_or(drag.frame.center());
                let angle = handles::rotation_between(
                    center,
                    drag.start,
                    drag.current,
                    self.uniform_scale,
                )?;
                (angle != 0.0).then(|| handles::rotation_matrix(center, angle))
            }
            DragMode::Skew(handle) => drag.frame.skew_matrix(handle, drag.current),
            DragMode::Draw | DragMode::Move | DragMode::Scale(_) | DragMode::Marquee { .. } => None,
        }
    }
}
