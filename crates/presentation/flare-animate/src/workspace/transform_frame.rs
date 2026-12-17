//! The Free Transform frame on the stage: the box around the selection (along the sides of a lone
//! turned instance, `flare_tools::free_transform::Frame`), its eight scale handles, and a rotate
//! knob off each corner (`flare_tools::free_transform::handles`).

use egui::{Color32, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2};
use flare_tools::free_transform::handles::{self, Handle};
use glamx::{DAffine2, DVec2};

use super::*;

impl Workspace {
    /// Draws the Free Transform frame when that tool is chosen and something is selected.
    /// `moving` is how far a move in progress has carried the selection.
    pub(super) fn draw_transform_frame(
        &self,
        painter: &Painter,
        to_screen: impl Fn(Pos2) -> Pos2,
        outline: Stroke,
        moving: Vec2,
    ) {
        if self.tool == Tool::FreeTransform
            && let Some(frame) = self.transform_box()
        {
            // The frame follows a move in progress, and shows the result of a scale, a turn or
            // a skew while it is dragged, along the selection's own sides.
            let shown = match self.drag {
                Some(drag) => match self.drag_edit(&drag) {
                    Some(drag_preview::DragEdit::Transform(m)) => drag.frame.moved_by(m),
                    _ if matches!(
                        drag.mode,
                        DragMode::Scale(_) | DragMode::Rotate | DragMode::Skew(_)
                    ) =>
                    {
                        drag.frame
                    }
                    _ => frame.moved_by(DAffine2::from_translation(DVec2::new(
                        f64::from(moving.x),
                        f64::from(moving.y),
                    ))),
                },
                None => frame,
            };
            let corners: Vec<Pos2> = shown.corners().into_iter().map(&to_screen).collect();
            painter.add(egui::Shape::closed_line(
                corners,
                Stroke::new(1.0, Color32::from_rgb(40, 120, 255)),
            ));
            // Each corner's rotate knob, out along its diagonal and joined to it by a short
            // stem: turning has a target of its own, apart from the square that scales.
            // Hidden while a drag is held, when the frame may be turned away from them.
            if self.drag.is_none() {
                for corner in handles::CORNERS {
                    let Some(knob) = shown.rotate_knob(corner, self.handle_radius) else {
                        continue;
                    };
                    let (from, to) = (to_screen(shown.handle(corner)), to_screen(knob));
                    // The stem starts at the square's edge, not under it.
                    let stem_from = from + (to - from).normalized() * 5.0;
                    painter.line_segment([stem_from, to], Stroke::new(1.0, outline.color));
                    painter.circle(to, 4.0, Color32::WHITE, outline);
                }
            }
            for handle in Handle::ALL {
                let at = to_screen(shown.handle(handle));
                let square = Rect::from_center_size(at, Vec2::splat(7.0));
                painter.rect_filled(square, 0.0, Color32::WHITE);
                painter.rect_stroke(square, 0.0, outline, StrokeKind::Outside);
            }
            self.draw_pivot(painter, &to_screen);
        }
    }
}
