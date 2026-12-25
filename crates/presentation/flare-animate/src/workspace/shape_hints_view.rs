//! The shape hint dots over the stage: each hint is a lettered dot on the first frame of its shape
//! tween (its start point) and on the frame the tween ends on (its end point). Rose while it is
//! not on an outline, amber once placed on the first keyframe, mint once placed on the last, so
//! what is placed reads at a glance. A dot being dragged is drawn where the pointer holds it.

use egui::{Align2, Color32, FontId, Painter, Pos2, Stroke};
use flare_tools::hints::HintSide;

use crate::workspace::*;

/// The dot's radius on screen, in points.
const DOT: f32 = 8.0;

const UNPLACED: Color32 = Color32::from_rgb(232, 110, 140);
const PLACED_START: Color32 = Color32::from_rgb(255, 184, 56);
const PLACED_END: Color32 = Color32::from_rgb(120, 222, 172);

impl Workspace {
    /// Draws the hint dots of the shape tween at the playhead, and the one being dragged.
    pub(in crate::workspace) fn draw_shape_hints(
        &self,
        painter: &Painter,
        to_screen: impl Fn(Pos2) -> Pos2,
    ) {
        if !matches!(
            self.tool,
            Tool::Select | Tool::Subselection | Tool::FreeTransform
        ) {
            return;
        }
        let held = self.springs.hints.drag;
        for dot in self.shape_hint_dots() {
            let at = match held {
                Some(drag) if drag.index == dot.index && drag.side == dot.side => drag.at,
                _ => dot.at,
            };
            let fill = match (dot.placed, dot.side) {
                (false, _) => UNPLACED,
                (true, HintSide::Start) => PLACED_START,
                (true, HintSide::End) => PLACED_END,
            };
            let centre = to_screen(Pos2::new(at.x as f32, at.y as f32));
            painter.circle(centre, DOT, fill, Stroke::new(1.0, Color32::BLACK));
            painter.text(
                centre,
                Align2::CENTER_CENTER,
                dot.letter,
                FontId::proportional(10.0),
                Color32::BLACK,
            );
        }
    }
}
