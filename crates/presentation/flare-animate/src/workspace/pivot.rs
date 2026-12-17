//! The pivot, Animate's transformation point: the point the Free Transform tool turns the
//! selection about, shown as a small circle that can be dragged. A single instance keeps its own
//! (an undoable edit of the instance, so it stays where it was put); a drawing that is not a
//! symbol, or several things selected together, get a temporary one that lasts while the same
//! selection does and goes along with what is moved or transformed. Without one, the middle of
//! the selection's box.

use egui::{Color32, Painter, Pos2, Stroke};
use flare_document::Content;
use flare_tools::ops::SpanRef;
use glamx::{DAffine2, DVec2};

use super::*;

/// A temporary pivot: the selection it is for, and where it is on the stage.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct TempPivot {
    pub(super) spans: Vec<SpanRef>,
    pub(super) at: Pos2,
}

impl Workspace {
    /// The selected instance when it is the only thing selected.
    pub(super) fn lone_instance(&self) -> Option<SpanRef> {
        let spans = self.selection_all();
        let ([at], Some(scene)) = (spans.as_slice(), self.scene_id()) else {
            return None;
        };
        matches!(
            ops::find_element(self.document(), scene, *at),
            Some(Content::Instance(_))
        )
        .then_some(*at)
    }

    /// Where the selection turns about: its temporary pivot, the lone instance's own, or the
    /// middle of its box.
    pub fn selection_pivot(&self) -> Option<Pos2> {
        let spans = self.selection_all();
        if spans.is_empty() {
            return None;
        }
        if let Some(temp) = &self.temp_pivot
            && temp.spans == spans
        {
            return Some(temp.at);
        }
        if let (Some(at), Some(scene)) = (self.lone_instance(), self.scene_id())
            && let Some(own) = flare_tools::pivot::pivot_of(self.document(), scene, at, self.frame)
        {
            return Some(own);
        }
        self.selection_bounds().map(|b| b.center())
    }

    /// Puts the selection's pivot at `to`: the lone instance's own, as one undo step, or a
    /// temporary one for anything else.
    pub fn set_selection_pivot(&mut self, to: Pos2) {
        self.temp_pivot = None;
        if let (Some(at), Some(scene)) = (self.lone_instance(), self.scene_id()) {
            let point = DVec2::new(f64::from(to.x), f64::from(to.y));
            let frame = self.frame;
            if let Some(commands) =
                flare_tools::pivot::set_pivot(self.document(), scene, at, frame, Some(point))
            {
                self.run_batch(commands, "move the pivot");
            }
            return;
        }
        let spans = self.selection_all();
        if !spans.is_empty() {
            self.temp_pivot = Some(TempPivot { spans, at: to });
        }
    }

    /// Puts the pivot back in the middle of the selection.
    pub fn reset_selection_pivot(&mut self) {
        self.temp_pivot = None;
        if let (Some(at), Some(scene)) = (self.lone_instance(), self.scene_id())
            && let Some(commands) =
                flare_tools::pivot::set_pivot(self.document(), scene, at, self.frame, None)
        {
            self.run_batch(commands, "reset the pivot");
        }
    }

    /// The temporary pivot of the selection as it is, to carry through an edit of it.
    pub(super) fn temp_pivot_to_carry(&self) -> Option<Pos2> {
        self.temp_pivot
            .as_ref()
            .filter(|t| t.spans == self.selection_all())
            .map(|t| t.at)
    }

    /// After the selection was transformed by `m`, its temporary pivot goes with it.
    pub(super) fn carry_temp_pivot(&mut self, carried: Option<Pos2>, m: DAffine2) {
        let Some(at) = carried else { return };
        let moved = m.transform_point2(DVec2::new(f64::from(at.x), f64::from(at.y)));
        self.temp_pivot = Some(TempPivot {
            spans: self.selection_all(),
            at: Pos2::new(moved.x as f32, moved.y as f32),
        });
    }

    /// A press on the pivot with the Free Transform tool takes it. True when it did.
    pub(super) fn begin_pivot_drag(&mut self, point: Pos2) -> bool {
        if self.tool != Tool::FreeTransform {
            return false;
        }
        let grab = self.handle_radius.max(f32::EPSILON);
        let Some(pivot) = self.selection_pivot() else {
            return false;
        };
        if (pivot - point).length() > grab {
            return false;
        }
        self.pivot_drag = Some(pivot);
        true
    }

    pub(super) fn update_pivot_drag(&mut self, point: Pos2) {
        if let Some(at) = &mut self.pivot_drag {
            *at = point;
        }
    }

    /// Lets go of the pivot: it stays where it was put, unless the drag was cancelled.
    pub(super) fn end_pivot_drag(&mut self, cancelled: bool) {
        if let Some(to) = self.pivot_drag.take()
            && !cancelled
        {
            self.set_selection_pivot(to);
        }
    }

    /// The pivot, a white circle with a dot, where the Free Transform tool shows it.
    pub(super) fn draw_pivot(&self, painter: &Painter, to_screen: impl Fn(Pos2) -> Pos2) {
        if self.tool != Tool::FreeTransform {
            return;
        }
        let Some(at) = self.pivot_drag.or_else(|| self.selection_pivot()) else {
            return;
        };
        let centre = to_screen(at);
        let ink = Stroke::new(1.0, Color32::from_rgb(40, 120, 255));
        painter.circle(centre, 4.5, Color32::WHITE, ink);
        painter.circle_filled(centre, 1.2, ink.color);
    }
}
