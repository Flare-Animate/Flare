//! The Free Transform frame on the stage: the box around the selection, its eight scale
//! handles, and a rotate knob off each corner (`flare_tools::free_transform::handles`).

use egui::{Color32, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2};
use flare_tools::free_transform::handles::{self, Handle};
use glamx::DVec2;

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
            && let Some(bounds) = self.selection_bounds()
        {
            // The handles follow a move in progress, or show the scaled result of a scale.
            let shown = match self.drag {
                Some(Drag {
                    mode: DragMode::Scale(handle),
                    bounds: grabbed,
                    current,
                    ..
                }) => handles::scale_for(grabbed, handle, current, self.uniform_scale).map_or(
                    grabbed,
                    |scale| {
                        let m = handles::matrix(grabbed, handle, scale);
                        let corner = |p: Pos2| {
                            let q = m.transform_point2(DVec2::new(f64::from(p.x), f64::from(p.y)));
                            Pos2::new(q.x as f32, q.y as f32)
                        };
                        Rect::from_two_pos(corner(grabbed.min), corner(grabbed.max))
                    },
                ),
                _ => bounds.translate(moving),
            };
            // A rotate or skew in progress shows the turned or sheared frame.
            if let Some(drag) = self.drag
                && let Some(m) = self.drag_matrix(&drag)
            {
                let corner = |p: Pos2| {
                    let q = m.transform_point2(DVec2::new(f64::from(p.x), f64::from(p.y)));
                    to_screen(Pos2::new(q.x as f32, q.y as f32))
                };
                let b = drag.bounds;
                let outline_points = vec![
                    corner(b.left_top()),
                    corner(b.right_top()),
                    corner(b.right_bottom()),
                    corner(b.left_bottom()),
                ];
                painter.add(egui::Shape::closed_line(outline_points, outline));
            }
            let frame = Rect::from_min_max(to_screen(shown.min), to_screen(shown.max));
            painter.rect_stroke(
                frame,
                0.0,
                Stroke::new(1.0, Color32::from_rgb(40, 120, 255)),
                StrokeKind::Outside,
            );
            // Each corner's rotate knob, out along its diagonal and joined to it by a short
            // stem: turning has a target of its own, apart from the square that scales.
            // Hidden while a drag is held, when the frame may be turned away from them.
            if self.drag.is_none() {
                for corner in handles::CORNERS {
                    let Some(knob) = handles::rotate_knob(shown, corner, self.handle_radius) else {
                        continue;
                    };
                    let (from, to) = (to_screen(corner.position(shown)), to_screen(knob));
                    // The stem starts at the square's edge, not under it.
                    let stem_from = from + (to - from).normalized() * 5.0;
                    painter.line_segment([stem_from, to], Stroke::new(1.0, outline.color));
                    painter.circle(to, 4.0, Color32::WHITE, outline);
                }
            }
            for handle in Handle::ALL {
                let at = to_screen(handle.position(shown));
                let square = Rect::from_center_size(at, Vec2::splat(7.0));
                painter.rect_filled(square, 0.0, Color32::WHITE);
                painter.rect_stroke(square, 0.0, outline, StrokeKind::Outside);
            }
            self.draw_pivot(painter, &to_screen);
        }
    }
}
