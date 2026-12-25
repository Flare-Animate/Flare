//! The subselection tool: dragging the points of a selected shape, and the handles of the curves
//! on either side of the point chosen.

use flare_document::Content;
use glamx::DVec2;

use crate::workspace::*;

/// How big a point of a shape is drawn, in screen points, inside its rim.
const ANCHOR_SIDE: f32 = 7.0;

/// The most points of a shape drawn at once: far more than a person can tell apart, and few
/// enough that the stage stays light.
pub(in crate::workspace) const MAX_ANCHORS_DRAWN: usize = 20_000;

/// A point being dragged: which shape, which segment's end, and where it is now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::workspace) struct AnchorDrag {
    pub(in crate::workspace) at: SpanRef,
    pub(in crate::workspace) segment: usize,
    /// Where the point was when it was grabbed.
    pub(in crate::workspace) from: Pos2,
    pub(in crate::workspace) to: Pos2,
    /// A handle of the curve `segment` is being dragged, not the point.
    pub(in crate::workspace) grip: Option<ops::Grip>,
}

impl Workspace {
    /// The points of the selected shape that can be dragged (none for instances).
    pub(in crate::workspace) fn anchor_points(&self) -> Vec<(usize, Pos2)> {
        let (Some(at), Some(scene)) = (self.selected, self.scene_id()) else {
            return Vec::new();
        };
        match ops::find_element(self.document(), scene, at) {
            Some(Content::Shape(shape)) => ops::anchors(shape),
            _ => Vec::new(),
        }
    }

    /// The point of the selected shape nearest `point`, if one is close enough to grab.
    fn anchor_near(&self, point: Pos2) -> Option<(SpanRef, usize)> {
        let at = self.selected?;
        let grab = self.handle_radius.max(f32::EPSILON);
        self.anchor_points()
            .into_iter()
            .map(|(segment, p)| (segment, (p - point).length()))
            .filter(|(_, distance)| *distance <= grab)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(segment, _)| (at, segment))
    }

    /// Chooses the point of the selected shape under `point`, for Delete. False when there is
    /// none there.
    pub(in crate::workspace) fn select_anchor_at(&mut self, point: Pos2) -> bool {
        let found = self.anchor_near(point);
        if let Some((at, segment)) = found {
            self.selected_anchor = Some((at, segment, self.active().revision()));
        }
        found.is_some()
    }

    /// Delete with a point chosen: takes it out of the outline, as one undo step. False when
    /// no point is chosen (the key then does what it always does).
    pub(in crate::workspace) fn delete_selected_anchor(&mut self) -> bool {
        let Some((at, segment, revision)) = self.selected_anchor.take() else {
            return false;
        };
        // A point chosen before some other edit may not be there any more.
        if revision != self.active().revision() || self.selected != Some(at) {
            return false;
        }
        let Some(scene) = self.scene_id() else {
            return false;
        };
        match ops::delete_anchor(self.document(), scene, at, segment) {
            Some(commands) => self.run_batch(commands, "delete the point"),
            None => {
                let message = tr!(self, "tools-anchor-minimum");
                self.report(message)
            }
        }
        true
    }

    /// The handles shown with the Subselection tool: those of the curves on either side of the
    /// chosen point, or of the point being dragged.
    pub(in crate::workspace) fn curve_handles(&self) -> Vec<ops::Handle> {
        let (Some(at), Some(scene)) = (self.selected, self.scene_id()) else {
            return Vec::new();
        };
        if self.tool != Tool::Subselection {
            return Vec::new();
        }
        let dragged = self.anchor_drag.filter(|d| d.at == at).map(|d| d.segment);
        let chosen = self
            .selected_anchor
            .filter(|(span, _, revision)| *span == at && *revision == self.active().revision())
            .map(|(_, segment, _)| segment);
        let Some(segment) = chosen.or(dragged) else {
            return Vec::new();
        };
        match ops::find_element(self.document(), scene, at) {
            Some(Content::Shape(shape)) => ops::handles_at(shape, segment),
            _ => Vec::new(),
        }
    }

    /// Starts dragging the handle or the point nearest `point`, if one is close enough to grab.
    /// A point grabbed with the Subselection tool becomes the chosen one, so its handles show.
    pub(in crate::workspace) fn begin_anchor_drag(&mut self, point: Pos2) {
        let Some(at) = self.selected else { return };
        let grab = self.handle_radius.max(f32::EPSILON);
        let on_anchor = self
            .anchor_points()
            .iter()
            .any(|(_, p)| (*p - point).length() <= grab);
        let handle = self
            .curve_handles()
            .into_iter()
            .map(|h| (h, (h.at - point).length()))
            .filter(|(_, distance)| *distance <= grab)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((h, _)) = handle.filter(|_| !on_anchor) {
            self.anchor_drag = Some(AnchorDrag {
                at,
                segment: h.segment,
                from: h.at,
                to: h.at,
                grip: Some(h.grip),
            });
            return;
        }
        let nearest = self
            .anchor_points()
            .into_iter()
            .map(|(segment, p)| (segment, p, (p - point).length()))
            .filter(|(_, _, distance)| *distance <= grab)
            .min_by(|a, b| a.2.total_cmp(&b.2));
        if let Some((segment, from, _)) = nearest {
            self.anchor_drag = Some(AnchorDrag {
                at,
                segment,
                from,
                to: from,
                grip: None,
            });
            if self.tool == Tool::Subselection {
                self.selected_anchor = Some((at, segment, self.active().revision()));
            }
        }
    }

    pub(in crate::workspace) fn update_anchor_drag(&mut self, point: Pos2) {
        if let Some(drag) = &mut self.anchor_drag {
            drag.to = point;
        }
    }

    /// Applies the drag as one undo step, unless it was cancelled.
    pub(in crate::workspace) fn end_anchor_drag(&mut self, cancelled: bool) {
        let (Some(drag), Some(scene)) = (self.anchor_drag.take(), self.scene_id()) else {
            return;
        };
        if cancelled {
            return;
        }
        if self.tool == Tool::ConvertAnchor {
            // A drag from a point makes it smooth, along the way it was dragged.
            let to = DVec2::new(f64::from(drag.to.x), f64::from(drag.to.y));
            if let Some(commands) =
                ops::convert_anchor(self.document(), scene, drag.at, drag.segment, Some(to))
            {
                self.run_batch(commands, "make the point smooth");
            }
            return;
        }
        // Alt as it is let go breaks a smooth point into a corner, as in Animate.
        if let Some(commands) = self.anchor_commands(drag, self.skew_modifier) {
            let what = match drag.grip {
                Some(_) => "move the handle",
                None => "move the point",
            };
            self.run_batch(commands, what);
            self.keep_anchor_chosen(drag.at);
        }
    }

    /// The edit a Subselection drag makes: what the stage shows while it is held, and what is
    /// applied when it is let go. With `corner` a dragged handle leaves the one across alone.
    pub(in crate::workspace) fn anchor_commands(
        &self,
        drag: AnchorDrag,
        corner: bool,
    ) -> Option<Vec<flare_commands::Command>> {
        let (document, scene) = (self.document(), self.scene_id()?);
        let to = DVec2::new(f64::from(drag.to.x), f64::from(drag.to.y));
        match drag.grip {
            Some(grip) => {
                ops::move_handle(document, scene, drag.at, drag.segment, grip, to, corner)
            }
            None => ops::move_anchor(document, scene, drag.at, drag.segment, to),
        }
    }

    /// An arrow key with a point chosen moves that point alone, on to another line it comes
    /// within half a screen pixel of. False when no point is chosen (the key then moves the
    /// selection).
    pub(in crate::workspace) fn nudge_anchor(&mut self, delta: egui::Vec2) -> bool {
        let Some((at, segment, revision)) = self.selected_anchor else {
            return false;
        };
        if self.tool != Tool::Subselection
            || Some(at) != self.selected
            || revision != self.active().revision()
        {
            return false;
        }
        let points = self.anchor_points();
        let Some((_, from)) = points.into_iter().find(|(i, _)| *i == segment) else {
            return false;
        };
        let target = from + delta;
        let snap = self.scene_id().and_then(|scene| {
            flare_tools::reshape::nudge_snap(
                self.document(),
                scene,
                at,
                segment,
                DVec2::new(f64::from(target.x), f64::from(target.y)),
                0.5 / f64::from(self.stage_scale()),
            )
        });
        let drag = AnchorDrag {
            at,
            segment,
            from,
            to: snap.map_or(target, |p| Pos2::new(p.x as f32, p.y as f32)),
            grip: None,
        };
        if let Some(commands) = self.anchor_commands(drag, false) {
            self.run_batch(commands, "move the point");
            self.keep_anchor_chosen(at);
        }
        true
    }

    /// After an edit of its shape, the chosen point stays chosen (the edit moved the revision).
    fn keep_anchor_chosen(&mut self, at: SpanRef) {
        if let Some((span, segment, _)) = self.selected_anchor
            && span == at
        {
            self.selected_anchor = Some((at, segment, self.active().revision()));
        }
    }

    /// The points of the selected shape, as squares with a dark rim, the chosen one filled. A
    /// brushed drawing has thousands of points: only those in view are drawn, at most
    /// [`MAX_ANCHORS_DRAWN`], all in one mesh of two plain quads each, so what the window sends
    /// to the graphics card stays small (thousands of separately drawn squares once made it more
    /// than the card takes, and the program closed).
    pub(in crate::workspace) fn draw_anchor_points(
        &self,
        painter: &egui::Painter,
        to_screen: &impl Fn(Pos2) -> Pos2,
    ) {
        let view = painter.clip_rect().expand(ANCHOR_SIDE);
        let chosen = self
            .selected_anchor
            .filter(|(span, _, _)| self.tool == Tool::Subselection && Some(*span) == self.selected)
            .map(|(_, segment, _)| segment);
        let mut mesh = egui::Mesh::default();
        let mut drawn = 0;
        for (segment, point) in self.anchor_points() {
            // Dragging a point with the Subselection tool moves it; with the Convert tool it
            // pulls a handle out of it, and the point stays.
            let at = self
                .anchor_drag
                .filter(|d| d.segment == segment && self.tool == Tool::Subselection)
                .map_or(point, |d| d.to);
            let centre = to_screen(at);
            if !view.contains(centre) {
                continue;
            }
            if drawn == MAX_ANCHORS_DRAWN {
                break;
            }
            drawn += 1;
            let fill = if chosen == Some(segment) {
                crate::workspace::ANCHOR_INK
            } else {
                egui::Color32::WHITE
            };
            let rim = egui::Rect::from_center_size(centre, egui::Vec2::splat(ANCHOR_SIDE + 3.0));
            mesh.add_colored_rect(rim, crate::workspace::ANCHOR_INK);
            mesh.add_colored_rect(
                egui::Rect::from_center_size(centre, egui::Vec2::splat(ANCHOR_SIDE)),
                fill,
            );
        }
        if drawn > 0 {
            painter.add(egui::Shape::mesh(mesh));
        }
    }

    /// The handles of the chosen point: a line from the point to each, and a dot to drag.
    pub(in crate::workspace) fn draw_curve_handles(
        &self,
        painter: &egui::Painter,
        to_screen: impl Fn(Pos2) -> Pos2,
    ) {
        let ink = egui::Stroke::new(1.0, crate::workspace::ANCHOR_INK);
        for handle in self.curve_handles() {
            let dragged = self
                .anchor_drag
                .filter(|d| d.grip == Some(handle.grip) && d.segment == handle.segment);
            let end = to_screen(dragged.map_or(handle.at, |d| d.to));
            painter.line_segment([to_screen(handle.anchor), end], ink);
            painter.circle(end, 3.5, egui::Color32::WHITE, ink);
        }
    }
}

impl Workspace {
    /// The shapes a click with an anchor tool may mean: the selected one, then the one under the
    /// pointer.
    fn anchor_targets(&self, point: Pos2) -> Vec<SpanRef> {
        let Some(scene) = self.scene_id() else {
            return Vec::new();
        };
        let is_shape = |at: &SpanRef| {
            matches!(
                ops::find_element(self.document(), scene, *at),
                Some(Content::Shape(_))
            )
        };
        let mut targets: Vec<SpanRef> = self.selected.into_iter().filter(is_shape).collect();
        if let Some(hit) = self.hit(point)
            && !targets.contains(&hit)
            && is_shape(&hit)
        {
            targets.push(hit);
        }
        targets
    }

    /// The point of the shape at `at` that is nearest `point`, if one is close enough to grab.
    fn nearest_anchor(&self, at: SpanRef, point: Pos2) -> Option<usize> {
        let scene = self.scene_id()?;
        let Some(Content::Shape(shape)) = ops::find_element(self.document(), scene, at) else {
            return None;
        };
        let grab = self.handle_radius.max(f32::EPSILON);
        ops::anchors(shape)
            .into_iter()
            .map(|(segment, p)| (segment, (p - point).length()))
            .filter(|(_, distance)| *distance <= grab)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(segment, _)| segment)
    }

    /// A click with the Add, Delete or Convert Anchor Point tool: it edits the outline of the
    /// selected shape, or of the one under the pointer, as one undo step.
    pub(in crate::workspace) fn anchor_click(&mut self, point: Pos2) {
        if !matches!(
            self.tool,
            Tool::AddAnchor | Tool::DeleteAnchor | Tool::ConvertAnchor
        ) {
            return;
        }
        let Some(scene) = self.scene_id() else { return };
        let here = DVec2::new(f64::from(point.x), f64::from(point.y));
        let grab = self.handle_radius.max(f32::EPSILON);
        for at in self.anchor_targets(point) {
            let near = self.nearest_anchor(at, point);
            let (commands, what) = match self.tool {
                Tool::AddAnchor => (
                    ops::add_anchor(self.document(), scene, at, here, f64::from(grab)),
                    "add the point",
                ),
                Tool::DeleteAnchor => (
                    near.and_then(|s| ops::delete_anchor(self.document(), scene, at, s)),
                    "delete the point",
                ),
                _ => (
                    near.and_then(|s| ops::convert_anchor(self.document(), scene, at, s, None)),
                    "make the point a corner",
                ),
            };
            if let Some(commands) = commands {
                self.selected = Some(at);
                self.also_selected.clear();
                self.run_batch(commands, what);
                return;
            }
            if self.tool == Tool::DeleteAnchor && near.is_some() {
                let message = tr!(self, "tools-anchor-minimum");
                self.report(message);
                return;
            }
        }
        // Nothing to edit there: another shape under the pointer is selected, so the next click
        // can edit it. Empty stage leaves the selection as it is.
        if let Some(hit) = self.hit(point)
            && self.selected != Some(hit)
        {
            self.select_at(point, false);
        }
    }
}
