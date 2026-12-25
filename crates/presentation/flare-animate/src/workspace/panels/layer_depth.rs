//! The Layer Depth panel (Window > Layer Depth): each layer of the scene, nearest first, with its
//! depth behind the stage, a key diamond that keys the depth on the frame shown, an Attach box,
//! and a track laid out by parallax, so that equal distances along it look equal on screen. The
//! camera's pans and zooms move a deeper layer less (`flare_document::parallax`). A value held
//! while it is dragged is one undo step when it is let go. The rules are in
//! `docs/decisions/LAYER-DEPTH.md`.

use egui::{Pos2, Rect, Sense, Ui, Vec2};
use flare_commands::{Command, layers};
use flare_core::{LayerId, SceneId};
use flare_document::{Document, Layer, MAX_DEPTH, MIN_DEPTH, parallax};
use flare_ui::{chrome, theme};

use crate::workspace::Workspace;

/// Height of a layer's track.
const TRACK_HEIGHT: f32 = 14.0;

/// Where `depth` sits on the track, `0` (nearest) to `1` (farthest): by how far it moves when the
/// camera pans, so the room near the stage is not taken up by the far depths.
pub(crate) fn track_pos(depth: f64) -> f32 {
    let (near, far) = (parallax(MIN_DEPTH), parallax(MAX_DEPTH));
    ((near - parallax(depth)) / (near - far)).clamp(0.0, 1.0) as f32
}

/// The depth at track position `u` (the inverse of [`track_pos`]), in whole pixels.
pub(crate) fn track_depth(u: f32) -> f64 {
    let (near, far) = (parallax(MIN_DEPTH), parallax(MAX_DEPTH));
    let u = if u.is_finite() {
        f64::from(u.clamp(0.0, 1.0))
    } else {
        0.0
    };
    let p = near - u * (near - far);
    (flare_document::FOCAL / p - flare_document::FOCAL)
        .round()
        .clamp(MIN_DEPTH, MAX_DEPTH)
}

/// Whether a layer takes a depth: the camera, folders, guides and masks do not (see
/// `flare_commands::layers::set_depth`).
fn takes_depth(layer: &Layer) -> bool {
    !(layer.is_camera() || layer.is_folder() || layer.is_guide() || layer.is_mask())
}

impl Workspace {
    pub(crate) fn layer_depth_panel(&mut self, ui: &mut Ui) {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| self.layer_depth_contents(ui));
    }

    fn layer_depth_contents(&mut self, ui: &mut Ui) {
        if !self.contexts.is_empty() {
            chrome::empty_state(ui, "panel-layer-depth", &tr!(self, "depth-in-symbol"));
            return;
        }
        let frame = self.frame;
        let mut rows: Vec<(LayerId, String, f64, bool)> = self
            .document()
            .scenes()
            .first()
            .map(|scene| {
                scene
                    .timeline()
                    .layers()
                    .iter()
                    .filter(|layer| takes_depth(layer))
                    .map(|layer| {
                        (
                            layer.id(),
                            layer.name().to_owned(),
                            layer.depth_at(frame),
                            layer.is_attached(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        rows.sort_by(|a, b| a.2.total_cmp(&b.2));
        ui.label(
            egui::RichText::new(tr!(self, "depth-hint"))
                .small()
                .color(theme::text_dim()),
        );
        ui.add_space(4.0);
        if rows.is_empty() {
            chrome::empty_state(ui, "panel-layer-depth", &tr!(self, "depth-none"));
            return;
        }
        for (layer, name, depth, attached) in rows {
            self.layer_depth_row(ui, layer, &name, depth, attached, frame);
            ui.add_space(4.0);
        }
    }

    /// One layer: its name and Attach box, then its key, its depth and its track.
    fn layer_depth_row(
        &mut self,
        ui: &mut Ui,
        layer: LayerId,
        name: &str,
        depth: f64,
        attached: bool,
        frame: u32,
    ) {
        let keyed_here = self.depth_key_state(layer, frame).0;
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(name).strong());
            let mut on = attached;
            let hint = tr!(self, "depth-attach-tip");
            if ui
                .checkbox(&mut on, tr!(self, "depth-attach"))
                .on_hover_text(hint)
                .changed()
            {
                self.set_layer_attached(layer, on);
            }
        });
        ui.horizontal(|ui| {
            let hint = if keyed_here {
                tr!(self, "depth-key-remove")
            } else {
                tr!(self, "depth-key-add")
            };
            let icon = if keyed_here {
                "frame-keyframe"
            } else {
                "frame-blank-keyframe"
            };
            if chrome::icon_button(ui, icon, 12.0, keyed_here, true, &hint).clicked() {
                self.toggle_layer_depth_key(layer);
            }
            self.depth_field(ui, layer, depth);
        });
        self.depth_track(ui, layer, depth);
    }

    /// Whether the layer has a key on `frame`, and whether it has any keys at all.
    fn depth_key_state(&self, layer: LayerId, frame: u32) -> (bool, bool) {
        let keys = self.layer(layer).map(Layer::depth_keys).unwrap_or(&[]);
        (keys.iter().any(|k| k.frame() == frame), !keys.is_empty())
    }

    /// The depth as a number. Dragged or typed in, it is shown and held, and applied once when it
    /// is let go; a value changed in any other way applies at once.
    fn depth_field(&mut self, ui: &mut Ui, layer: LayerId, depth: f64) {
        let id = egui::Id::NULL.with(("depth-held", layer.as_uuid()));
        let mut value: f64 = ui.data(|d| d.get_temp(id)).unwrap_or(depth);
        let response = ui.add(
            flare_ui::number_field(&mut value)
                .suffix(" px")
                .speed(2.0)
                .range(MIN_DEPTH..=MAX_DEPTH)
                .max_decimals(0),
        );
        let editing = response.dragged() || response.has_focus();
        if editing {
            ui.data_mut(|d| d.insert_temp(id, value));
        }
        let finished = response.drag_stopped() || response.lost_focus();
        let instant = response.changed() && !editing;
        if (finished || instant) && (value - depth).abs() > f64::EPSILON {
            self.set_layer_depth_at_playhead(layer, value);
        }
        if finished || instant {
            ui.data_mut(|d| d.remove::<f64>(id));
        }
    }

    /// The track: a bar from the nearest depth to the farthest, the stage plane marked, and a
    /// handle at the layer's depth. Drag the handle, or click the track, to move the layer.
    fn depth_track(&mut self, ui: &mut Ui, layer: LayerId, depth: f64) {
        let width = (ui.available_width() - 4.0).max(48.0);
        let (track, response) =
            ui.allocate_exact_size(Vec2::new(width, TRACK_HEIGHT), Sense::click_and_drag());
        let id = egui::Id::NULL.with(("depth-track-held", layer.as_uuid()));
        let shown = ui.data(|d| d.get_temp::<f64>(id)).unwrap_or(depth);
        let painter = ui.painter();
        let y = track.center().y;
        painter.line_segment(
            [Pos2::new(track.left(), y), Pos2::new(track.right(), y)],
            egui::Stroke::new(2.0, theme::border()),
        );
        let stage_x = track.left() + track_pos(0.0) * track.width();
        painter.line_segment(
            [Pos2::new(stage_x, y - 5.0), Pos2::new(stage_x, y + 5.0)],
            egui::Stroke::new(1.0, theme::text_dim()),
        );
        let hx = track.left() + track_pos(shown) * track.width();
        let handle = Rect::from_center_size(Pos2::new(hx, y), Vec2::new(8.0, TRACK_HEIGHT * 0.8));
        let hot = response.hovered() || response.dragged();
        painter.rect_filled(handle, 2.0, theme::accent());
        painter.rect_stroke(
            handle,
            2.0,
            egui::Stroke::new(if hot { 1.5 } else { 1.0 }, theme::text()),
            egui::StrokeKind::Inside,
        );
        if (response.dragged() || response.clicked())
            && let Some(at) = response.interact_pointer_pos()
        {
            let value = track_depth((at.x - track.left()) / track.width().max(1.0));
            ui.data_mut(|d| d.insert_temp(id, value));
        }
        if response.drag_stopped() || response.clicked() {
            let value = ui.data(|d| d.get_temp::<f64>(id));
            ui.data_mut(|d| d.remove::<f64>(id));
            if let Some(value) = value
                && (value - depth).abs() > f64::EPSILON
            {
                self.set_layer_depth_at_playhead(layer, value);
            }
        }
    }

    /// Sets the layer's depth as the panel does on the frame shown: a key there when the layer is
    /// keyed, else its one depth. One undo step.
    pub(crate) fn set_layer_depth_at_playhead(&mut self, layer: LayerId, value: f64) {
        let frame = self.frame;
        let keyed = self.depth_key_state(layer, frame).1;
        if keyed {
            self.edit_layer_depth("change the layer depth", layer, |document, scene, id| {
                layers::key_depth(document, scene, id, frame, value)
            });
        } else {
            self.edit_layer_depth("change the layer depth", layer, |document, scene, id| {
                layers::set_depth(document, scene, id, value)
            });
        }
    }

    /// Keys the layer's depth on the frame shown, or removes the key there. One undo step.
    pub(crate) fn toggle_layer_depth_key(&mut self, layer: LayerId) {
        let frame = self.frame;
        if self.depth_key_state(layer, frame).0 {
            self.edit_layer_depth("remove the depth key", layer, |document, scene, id| {
                layers::remove_depth_key(document, scene, id, frame)
            });
        } else {
            let depth = self.layer(layer).map_or(0.0, |l| l.depth_at(frame));
            self.edit_layer_depth("key the depth", layer, |document, scene, id| {
                layers::key_depth(document, scene, id, frame, depth)
            });
        }
    }

    /// Attaches the layer to the camera, or detaches it. One undo step when it changes.
    pub(crate) fn set_layer_attached(&mut self, layer: LayerId, attached: bool) {
        self.edit_layer_depth("attach the layer", layer, |document, scene, id| {
            layers::set_attached(document, scene, id, attached)
        });
    }

    /// Asks `flare_commands::layers` for the commands that do `build` to `layer`, and runs them.
    /// A layer that is no longer there is not worth a message; any other refusal is shown.
    fn edit_layer_depth(
        &mut self,
        what: &str,
        layer: LayerId,
        build: impl FnOnce(&Document, SceneId, LayerId) -> Result<Vec<Command>, layers::LayerRefusal>,
    ) {
        let Some(scene) = self.scene_id() else { return };
        match build(self.document(), scene, layer) {
            Ok(commands) if commands.is_empty() => {}
            Ok(commands) => self.run_batch(commands, what),
            Err(layers::LayerRefusal::NoSuchLayer) => {}
            Err(refusal) => self.report(refusal.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;

    #[test]
    fn the_track_runs_from_the_nearest_depth_on_the_left_to_the_farthest_on_the_right() {
        assert_eq!(track_pos(MIN_DEPTH), 0.0);
        assert_eq!(track_pos(MAX_DEPTH), 1.0);
        assert!(
            track_pos(0.0) > 0.0 && track_pos(0.0) < 1.0,
            "the stage plane is inside it"
        );
        assert!(track_pos(100.0) > track_pos(0.0), "deeper is further right");
    }

    #[test]
    fn a_track_position_gives_back_the_depth_it_was_made_from() {
        for depth in [MIN_DEPTH, -100.0, 0.0, 120.0, 900.0, MAX_DEPTH] {
            let back = track_depth(track_pos(depth));
            assert!((back - depth).abs() <= 1.0, "{depth} came back as {back}");
        }
        assert_eq!(
            track_depth(f32::NAN),
            MIN_DEPTH,
            "a bad position reads as the nearest"
        );
    }
}
