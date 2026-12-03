//! Insert > Stick Figure and Stick Figure with Rig: a head, body, two arms and two legs on six new layers, drawn in the
//! stroke color and width in hand and as the Object Drawing switch says. The figure is
//! `flare_tools::stick_figure`, the same the command line and the MCP server place.

use flare_core::Rgba8;
use flare_tools::stick_figure::{self, RigNames, StickFigure};

use super::*;

impl Workspace {
    /// The figure across the middle of the stage, four fifths of its height, in the stroke color
    /// and width in hand; `None` (said aloud) when the document has no scene.
    fn stick_figure_in_hand(&mut self) -> Option<(flare_core::SceneId, StickFigure)> {
        let Some(scene) = self.scene_id() else {
            let message = tr!(self, "tools-no-scene");
            self.report(message);
            return None;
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
        Some((scene, figure))
    }

    /// Places a stick figure across the middle of the stage, four fifths of its height, as one
    /// undo step; the head layer becomes the layer in hand. A document with no scene, or a layer
    /// that cannot be made, says why and changes nothing.
    pub fn insert_stick_figure(&mut self) -> bool {
        let Some((scene, figure)) = self.stick_figure_in_hand() else {
            return false;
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

    /// The same figure as one symbol of limbs with a rig, as one undo step; the Rigs panel then
    /// shows its rig, ready to pose and key. The layer holding it becomes the layer in hand.
    pub fn insert_rigged_stick_figure(&mut self) -> bool {
        let Some((scene, figure)) = self.stick_figure_in_hand() else {
            return false;
        };
        let parts: Vec<String> = stick_figure::PART_KEYS
            .iter()
            .map(|key| self.tr(key))
            .collect();
        let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
        let (name, upper, lower) = (
            self.tr("figure-insert"),
            self.tr("figure-part-upper"),
            self.tr("figure-part-lower"),
        );
        let Some(names) = RigNames::new(&name, &parts, &upper, &lower) else {
            return false;
        };
        let label = tr!(self, "figure-insert-rigged");
        let outcome =
            stick_figure::place_rigged(self.document(), scene, self.frame, &figure, &names)
                .map_err(|e| e.to_string())
                .and_then(|placed| {
                    let ids = (placed.symbol, placed.layer);
                    self.active_mut()
                        .apply_labeled(placed.commands, &label)
                        .map(|()| ids)
                        .map_err(|e| e.to_string())
                });
        match outcome {
            Ok((symbol, layer)) => {
                self.current_layer = Some(layer);
                self.also_selected.clear();
                self.selected = None;
                self.rigs.selected = Some(symbol);
                self.show_pane(Pane::Rigs);
                let message = tr!(self, "figure-inserted-rigged");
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
