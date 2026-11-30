//! Insert > Stick Figure: a head, body, two arms and two legs on six new layers, drawn in the
//! stroke color and width in hand and as the Object Drawing switch says. The figure is
//! `flare_tools::stick_figure`, the same the command line and the MCP server place.

use flare_core::Rgba8;
use flare_tools::stick_figure::{self, StickFigure};

use super::*;

impl Workspace {
    /// Places a stick figure across the middle of the stage, four fifths of its height, as one
    /// undo step; the head layer becomes the layer in hand. A document with no scene, or a layer
    /// that cannot be made, says why and changes nothing.
    pub fn insert_stick_figure(&mut self) -> bool {
        let Some(scene) = self.scene_id() else {
            let message = tr!(self, "tools-no-scene");
            self.report(message);
            return false;
        };
        let stage = self.document().stage();
        let (w, h) = (f64::from(stage.width()), f64::from(stage.height()));
        let c = self.paint.stroke_color.to_array();
        // The stroke color is black until the person turns the stroke on; a figure is all line,
        // so it uses the color even then.
        let figure = StickFigure {
            x: w / 2.0,
            top: h * 0.1,
            height: h * 0.8,
            line_width: f64::from(self.paint.stroke_width.max(1.0)),
            color: Rgba8::new(c[0], c[1], c[2], c[3]),
            merged: !self.paint.object_drawing,
        };
        let names: Vec<String> = stick_figure::PART_KEYS
            .iter()
            .map(|key| self.tr(key))
            .collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let label = tr!(self, "figure-insert");
        let outcome = stick_figure::place(self.document(), scene, self.frame, &figure, &names)
            .map_err(|e| e.to_string())
            .and_then(|placed| {
                let head = placed.layers.first().copied();
                self.active_mut()
                    .apply_labeled(placed.commands, &label)
                    .map(|()| head)
                    .map_err(|e| e.to_string())
            });
        match outcome {
            Ok(head) => {
                self.current_layer = head;
                self.also_selected.clear();
                self.selected = None;
                let message = tr!(self, "figure-inserted");
                self.report(message);
                true
            }
            Err(error) => {
                self.report(error);
                false
            }
        }
    }
}
