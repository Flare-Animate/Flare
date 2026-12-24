//! What Envelope and Distortion draw over the stage: the outline the mesh makes, its tangent lines
//! and handles. Squares are corners, circles the tangents of the sides (Envelope) or the middles of
//! the sides (Distort), as Animate draws them.

use egui::{Color32, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2};
use flare_document::envelope::CORNERS;
use flare_tools::envelope::Kind;

use super::bend::handles_of;
use crate::workspace::*;

/// The colour of the bend's outline and handles: the Free Transform frame's blue.
const INK: Color32 = Color32::from_rgb(40, 120, 255);
/// A handle's square, in screen points.
const SQUARE: f32 = 7.0;

impl Workspace {
    /// Draws the open envelope or distortion over the stage, when the Free Transform tool is in
    /// hand.
    pub(in crate::workspace) fn draw_bend(
        &self,
        painter: &Painter,
        to_screen: impl Fn(Pos2) -> Pos2,
    ) {
        if self.tool != Tool::FreeTransform {
            return;
        }
        let Some((kind, mesh)) = self.bend_shown() else {
            return;
        };
        let at = |i: usize| {
            let p = mesh[i];
            to_screen(Pos2::new(p.x as f32, p.y as f32))
        };
        let line = Stroke::new(1.5, INK);
        match kind {
            Kind::Envelope => {
                // The sides, clockwise: top, right, bottom, left, each as a curve, with the
                // straight lines from each corner to its tangents.
                for side in [
                    [0, 1, 2, 3],
                    [3, 7, 11, 15],
                    [15, 14, 13, 12],
                    [12, 8, 4, 0],
                ] {
                    let [a, b, c, d] = side.map(at);
                    painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
                        [a, b, c, d],
                        false,
                        Color32::TRANSPARENT,
                        line,
                    ));
                    let thin = Stroke::new(1.0, INK);
                    painter.line_segment([a, b], thin);
                    painter.line_segment([d, c], thin);
                }
            }
            Kind::Distort => {
                let corners: Vec<Pos2> = CORNERS.iter().map(|&i| at(i)).collect();
                painter.add(egui::Shape::closed_line(corners, line));
            }
        }
        let hot = self.bend_hot();
        for (i, pos) in handles_of(kind, &mesh) {
            let p = to_screen(Pos2::new(pos.x as f32, pos.y as f32));
            let fill = if hot == Some(i) { INK } else { Color32::WHITE };
            let square = match kind {
                Kind::Envelope => CORNERS.contains(&i),
                Kind::Distort => i < 4,
            };
            if square {
                let r = Rect::from_center_size(p, Vec2::splat(SQUARE));
                painter.rect_filled(r, 0.0, fill);
                painter.rect_stroke(r, 0.0, Stroke::new(1.0, INK), StrokeKind::Middle);
            } else {
                painter.circle(p, SQUARE * 0.45, fill, Stroke::new(1.0, INK));
            }
        }
    }
}
