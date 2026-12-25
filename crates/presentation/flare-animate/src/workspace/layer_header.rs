//! The buttons above the layer names, beside the ruler: one over each column of toggles (solo,
//! sound, eye, lock, outline), which turns it on or off for every layer at once, as Animate's eye,
//! lock and outline buttons over its layers do.

use egui::{Color32, Painter, Pos2, Rect, Vec2};
use flare_commands::{Command, LayerChange};
use flare_document::Layer;

use super::timeline::{Layout, ROW};
use super::*;

/// A column of toggles in the layer rows, and the button over it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LayerColumn {
    Solo,
    Sound,
    Eye,
    Lock,
    Outline,
}

impl LayerColumn {
    /// The column under `x`, by the same edges a click on a row's toggles uses.
    pub(super) fn at(x: f32, edge: f32) -> Option<Self> {
        let from_edge = edge - x;
        match from_edge {
            d if (72.0..90.0).contains(&d) => Some(Self::Solo),
            d if (54.0..72.0).contains(&d) => Some(Self::Sound),
            d if (36.0..54.0).contains(&d) => Some(Self::Eye),
            d if (18.0..36.0).contains(&d) => Some(Self::Lock),
            d if (0.0..18.0).contains(&d) => Some(Self::Outline),
            _ => None,
        }
    }
}

/// What the button over a column does to every layer: `Some(on)` sets each layer's toggle to
/// `on`. Solo, when any layer is solo, is taken off all of them (so everything shows again);
/// the others are turned off when every layer has them, and on for all otherwise.
pub(super) fn set_all_to(column: LayerColumn, states: &[bool]) -> Option<bool> {
    if states.is_empty() {
        return None;
    }
    let all = states.iter().all(|on| *on);
    let any = states.iter().any(|on| *on);
    Some(match column {
        LayerColumn::Solo => !any,
        _ => !all,
    })
}

impl Workspace {
    /// Whether `layer` has the toggle of `column` on: solo, silenced, shown, locked, outlined.
    fn layer_toggle(&self, layer: &Layer, column: LayerColumn) -> bool {
        match column {
            LayerColumn::Solo => layer.is_solo(),
            LayerColumn::Sound => layer.is_muted(),
            LayerColumn::Eye => layer.is_visible(),
            LayerColumn::Lock => layer.is_locked(),
            LayerColumn::Outline => self.is_layer_outlined(layer.id()),
        }
    }

    /// Every layer's toggle of `column`, in the timeline's order.
    fn column_states(&self, column: LayerColumn) -> Vec<bool> {
        self.document()
            .scenes()
            .first()
            .map(|s| {
                s.timeline()
                    .layers()
                    .iter()
                    .map(|l| self.layer_toggle(l, column))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The button over `column`: the toggle of every layer on or off. A change of the layers is
    /// one undo step; outlines are a way of looking, so they are not one.
    pub(super) fn toggle_all_layers(&mut self, column: LayerColumn) {
        let Some(on) = set_all_to(column, &self.column_states(column)) else {
            return;
        };
        let Some(scene) = self.scene_id() else { return };
        let layers: Vec<(flare_core::LayerId, bool)> = self
            .document()
            .scenes()
            .first()
            .map(|s| {
                s.timeline()
                    .layers()
                    .iter()
                    .map(|l| (l.id(), self.layer_toggle(l, column)))
                    .collect()
            })
            .unwrap_or_default();
        if column == LayerColumn::Outline {
            for (id, _) in layers {
                if on {
                    self.display.outlined_layers.insert(id);
                } else {
                    self.display.outlined_layers.remove(&id);
                }
            }
            return;
        }
        let change = |on: bool| match column {
            LayerColumn::Solo => LayerChange::Solo(on),
            LayerColumn::Sound => LayerChange::Muted(on),
            LayerColumn::Eye => LayerChange::Visible(on),
            LayerColumn::Lock | LayerColumn::Outline => LayerChange::Locked(on),
        };
        let commands: Vec<Command> = layers
            .into_iter()
            .filter(|(_, now)| *now != on)
            .map(|(layer, _)| Command::UpdateLayer {
                scene,
                layer,
                change: change(on),
            })
            .collect();
        let what = match column {
            LayerColumn::Solo => "change the solo",
            LayerColumn::Sound => "change the layer's sound",
            LayerColumn::Eye => "change visibility",
            LayerColumn::Lock | LayerColumn::Outline => "change the lock",
        };
        self.run_batch(commands, what);
        self.validate_selection();
    }

    /// A click on the ruler's row over the layer names: the button of the column it is over.
    /// True when it was one.
    pub(super) fn layer_header_click(&mut self, l: &Layout, p: Pos2) -> bool {
        if p.y < l.ruler_top || p.y >= l.ruler_top + ROW || !l.on_labels(p) {
            return false;
        }
        match LayerColumn::at(p.x, l.label_edge) {
            Some(column) => {
                self.toggle_all_layers(column);
                true
            }
            None => false,
        }
    }

    /// Paints the buttons over the toggles, in the ruler's row: bright when every layer has the
    /// toggle on (any, for solo), faint otherwise.
    pub(super) fn layer_header(&self, ui: &egui::Ui, painter: &Painter, l: &Layout) {
        let (ink, dim) = (flare_ui::theme::text(), flare_ui::theme::text_disabled());
        let y = l.ruler_top;
        let band = Rect::from_min_max(
            Pos2::new(l.labels_left, y),
            Pos2::new(l.label_edge, y + ROW),
        );
        painter.rect_filled(band, 0.0, flare_ui::theme::panel_raised());
        let icon_at = |x: f32, name: &str, tint: Color32| {
            flare_ui::icons::image(name, 14.0, tint).paint_at(
                ui,
                Rect::from_min_size(Pos2::new(x, y + 3.0), Vec2::splat(14.0)),
            );
        };
        let all = |column| {
            let states = self.column_states(column);
            !states.is_empty() && states.iter().all(|on| *on)
        };
        let any_solo = self.column_states(LayerColumn::Solo).iter().any(|on| *on);
        let lit = |on: bool| if on { flare_ui::theme::accent() } else { dim };
        icon_at(l.label_edge - 88.0, "layer-solo", lit(any_solo));
        let muted = all(LayerColumn::Sound);
        icon_at(
            l.label_edge - 70.0,
            if muted { "sound-mute" } else { "sound" },
            if muted { ink } else { dim },
        );
        let hidden = self.column_states(LayerColumn::Eye).iter().all(|on| !*on);
        icon_at(
            l.label_edge - 52.0,
            if hidden { "eye-off" } else { "eye" },
            if hidden { dim } else { ink },
        );
        let locked = all(LayerColumn::Lock);
        icon_at(
            l.label_edge - 34.0,
            if locked { "lock" } else { "lock-open" },
            if locked { ink } else { dim },
        );
        let square = Rect::from_min_size(
            Pos2::new(l.label_edge - 14.0, y + ROW / 2.0 - 5.0),
            Vec2::splat(10.0),
        );
        // Hollow while every layer shows as outlines, as each row's square is.
        if all(LayerColumn::Outline) {
            painter.rect_stroke(
                square.shrink(1.0),
                2.0,
                egui::Stroke::new(2.0, ink),
                egui::StrokeKind::Inside,
            );
        } else {
            painter.rect_filled(square, 2.0, dim);
        }
    }
}
