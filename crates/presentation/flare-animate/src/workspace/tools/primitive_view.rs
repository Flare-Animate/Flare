//! What the Rectangle and Oval Primitives draw over the stage: the handles of the selected one
//! (squares for a corner's radius, circles for an oval's angles and hole), and while a handle is
//! dragged, the outline it would make.

use egui::{Color32, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2};
use flare_tools::primitive::{Handle, preview};

use crate::workspace::*;

/// The colour of the handles and the outline they would make: the Free Transform frame's blue.
const INK: Color32 = Color32::from_rgb(40, 120, 255);
/// A handle's square, in screen points.
const SQUARE: f32 = 7.0;

impl Workspace {
    /// Draws the handles of the shown primitive, and the outline a held handle would make.
    pub(in crate::workspace) fn draw_primitive(
        &self,
        painter: &Painter,
        to_screen: impl Fn(Pos2) -> Pos2,
    ) {
        let Some((at, _, _)) = self.primitive_shown() else {
            return;
        };
        let held = self.springs.primitive.held;
        if let (Some(held), Some(scene)) = (held, self.scene_id())
            && let Ok(outline) = preview(
                self.document(),
                scene,
                at,
                held.handle,
                glamx::DVec2::new(f64::from(held.to.x), f64::from(held.to.y)),
            )
            && let Ok(lines) = flare_document::flatten_outline(&outline)
        {
            let ink = Stroke::new(1.5, INK);
            for line in lines {
                let points: Vec<Pos2> = line
                    .points
                    .iter()
                    .map(|p| to_screen(Pos2::new(p.x as f32, p.y as f32)))
                    .collect();
                if line.closed {
                    painter.add(egui::Shape::closed_line(points, ink));
                } else {
                    painter.add(egui::Shape::line(points, ink));
                }
            }
        }
        for handle in self.primitive_handles() {
            // A held handle follows the pointer; the others stay where the outline has them.
            let at = match held {
                Some(h) if h.handle == handle.handle => to_screen(h.to),
                _ => to_screen(Pos2::new(handle.at.x as f32, handle.at.y as f32)),
            };
            let fill = if held.is_some_and(|h| h.handle == handle.handle) {
                INK
            } else {
                Color32::WHITE
            };
            match handle.handle {
                Handle::Corner(_) => {
                    let r = Rect::from_center_size(at, Vec2::splat(SQUARE));
                    painter.rect_filled(r, 0.0, fill);
                    painter.rect_stroke(r, 0.0, Stroke::new(1.0, INK), StrokeKind::Middle);
                }
                Handle::Start | Handle::End | Handle::Inner => {
                    painter.circle(at, SQUARE * 0.45, fill, Stroke::new(1.0, INK));
                }
            }
        }
    }
}
