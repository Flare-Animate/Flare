//! Snap Align while a selection moves (View > Snapping): the move is corrected so the selection's
//! box lines up with the edges and centres of the artwork around it, and each line it lines up on
//! is drawn over the stage while the drag lasts. The library does the arithmetic
//! (`flare_tools::snap_align`); this file gathers the boxes and draws the lines.

use egui::{Color32, Painter, Pos2, Stroke, Vec2};
use flare_tools::snap_align::{self, AlignLine, Alignment};

use super::*;

/// The colour of the guide lines: a magenta that reads on the artwork and on either stage colour.
const LINE: Color32 = Color32::from_rgb(255, 0, 170);

impl Workspace {
    /// The move of `delta` (in stage units, already grid-snapped when the grid is) with Snap Align
    /// applied, and the guide lines it lines up on. With Snap Align off, or nothing to line up
    /// with, the move is returned as it is and there are no lines.
    pub(super) fn snapped_move(&self, delta: Vec2) -> (Vec2, Vec<AlignLine>) {
        let settings = self.display.align;
        if !settings.enabled {
            return (delta, Vec::new());
        }
        let (Some(scene), Some(moving)) = (
            self.scene_id(),
            self.selection_rects().into_iter().reduce(|a, b| a.union(b)),
        ) else {
            return (delta, Vec::new());
        };
        let spans = self.selection_all();
        let targets = snap_align::align_targets(self.document(), scene, self.frame, &spans);
        match snap_align::align(
            moving.translate(delta),
            &targets,
            &settings,
            self.display.stage_zoom,
        ) {
            Some(Alignment {
                delta: correction,
                lines,
            }) => (delta + correction, lines),
            None => (delta, Vec::new()),
        }
    }

    /// Draws the guide lines of a move being dragged, over the stage. Nothing is drawn for any
    /// other drag, nor when nothing lines up.
    pub(super) fn draw_align_lines(&self, painter: &Painter, to_screen: impl Fn(Pos2) -> Pos2) {
        let Some(drag) = self.drag.filter(|d| d.mode == DragMode::Move) else {
            return;
        };
        let (_, lines) = self.snapped_move(self.move_delta(&drag));
        let stroke = Stroke::new(1.0, LINE);
        for line in lines {
            let (from, to) = if line.vertical {
                (Pos2::new(line.at, line.from), Pos2::new(line.at, line.to))
            } else {
                (Pos2::new(line.from, line.at), Pos2::new(line.to, line.at))
            };
            painter.line_segment([to_screen(from), to_screen(to)], stroke);
        }
    }
}
