//! The Game panel's inspector: the world's physics (gravity), and the chosen entity's components
//! as typed fields. A field is edited as the command line sets it (`flare_tools::game::set_field`),
//! so the same checks refuse the same values, and a drag or typing is one undo step.

use egui::{ComboBox, ScrollArea, TextEdit, Ui};
use flare_game::{Component, ComponentKind, EntityId};
use flare_tools::game::{Field, FieldKind, fields_of};

use super::game::PendingField;
use crate::workspace::Workspace;

/// Gravity presets: name key, and pixels per second squared downward.
const GRAVITY: [(&str, f64); 3] = [
    ("game-gravity-none", 0.0),
    ("game-gravity-earth", 980.0),
    ("game-gravity-moon", 160.0),
];

impl Workspace {
    pub(crate) fn game_inspector(&mut self, ui: &mut Ui, height: f32) {
        ScrollArea::vertical()
            .id_salt("game-inspector")
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.game_world_settings(ui);
                ui.separator();
                self.game_entity_settings(ui);
            });
    }

    /// Gravity as two numbers and three presets: the world's physics.
    fn game_world_settings(&mut self, ui: &mut Ui) {
        ui.strong(tr!(self, "game-world"));
        ui.label(tr!(self, "game-gravity"));
        let gravity = self.document().game().map_or((0.0, 0.0), |g| g.gravity());
        let (mut x, mut y) = self.game.gravity.unwrap_or(gravity);
        let (mut done, mut edited) = (false, false);
        ui.horizontal(|ui| {
            for value in [&mut x, &mut y] {
                let response = ui.add(flare_ui::number_field(value).speed(1.0));
                edited |= response.changed();
                done |= response.drag_stopped() || response.lost_focus();
            }
        });
        if edited {
            self.game.gravity = Some((x, y));
        }
        if done
            && let Some((x, y)) = self.game.gravity.take()
            && (x, y) != gravity
        {
            self.game_set_gravity(x, y);
        }
        ui.horizontal_wrapped(|ui| {
            for (key, down) in GRAVITY {
                let label = self.tr(key);
                if ui.button(label).clicked() && gravity != (0.0, down) {
                    self.game_set_gravity(0.0, down);
                }
            }
        });
    }

    fn game_entity_settings(&mut self, ui: &mut Ui) {
        let Some(entity) = self.game.selected else {
            ui.weak(tr!(self, "game-no-selection"));
            return;
        };
        let Some((name, components)) =
            self.document()
                .game()
                .and_then(|g| g.entity(entity))
                .map(|e| {
                    (
                        e.name().to_owned(),
                        e.components().cloned().collect::<Vec<Component>>(),
                    )
                })
        else {
            return;
        };
        ui.horizontal(|ui| {
            ui.strong(format!("{name}  #{entity}"));
            if ui.button(tr!(self, "game-remove-entity")).clicked() {
                self.game_remove_entity();
            }
        });
        for component in &components {
            let kind = component.kind();
            let mut remove = false;
            egui::CollapsingHeader::new(kind.name())
                .id_salt((entity, kind))
                .default_open(true)
                .show(ui, |ui| {
                    egui::Grid::new((entity, kind, "fields"))
                        .num_columns(2)
                        .show(ui, |ui| {
                            for field in fields_of(component) {
                                ui.label(field.name);
                                self.game_field(ui, entity, kind, &field);
                                ui.end_row();
                            }
                        });
                    remove = ui
                        .small_button(tr!(self, "game-remove-component"))
                        .clicked();
                });
            if remove {
                self.game.kind = kind;
                self.game_remove_component(kind);
            }
        }
        self.game_add_component_row(ui, &components);
    }

    fn game_add_component_row(&mut self, ui: &mut Ui, held: &[Component]) {
        let free: Vec<ComponentKind> = ComponentKind::ALL
            .into_iter()
            .filter(|k| !held.iter().any(|c| c.kind() == *k))
            .collect();
        if free.is_empty() {
            return;
        }
        if !free.contains(&self.game.kind) {
            self.game.kind = free[0];
        }
        ui.horizontal_wrapped(|ui| {
            ComboBox::from_id_salt("game-add-kind")
                .selected_text(self.game.kind.name())
                .show_ui(ui, |ui| {
                    for kind in &free {
                        ui.selectable_value(&mut self.game.kind, *kind, kind.name());
                    }
                });
            if ui.button(tr!(self, "game-add-component")).clicked() {
                let kind = self.game.kind;
                // A script has no default name, so it starts with one.
                let fields = if kind == ComponentKind::Script {
                    "name=main"
                } else {
                    ""
                };
                self.game_set_component(kind, fields);
            }
        });
    }

    /// One field's control. A drag or typing is held back until it ends; a switch or a choice is
    /// made at once.
    fn game_field(&mut self, ui: &mut Ui, entity: EntityId, kind: ComponentKind, field: &Field) {
        let mine = |p: &PendingField| p.entity == entity && p.kind == kind && p.name == field.name;
        let held = self
            .game
            .pending
            .as_ref()
            .filter(|p| mine(p))
            .map(|p| p.value.clone());
        let shown = held.clone().unwrap_or_else(|| field.value.clone());
        let mut commit: Option<String> = None;
        match field.kind {
            FieldKind::Number | FieldKind::Whole => {
                let mut value: f64 = shown.parse().unwrap_or(0.0);
                let step = if field.kind == FieldKind::Whole {
                    1.0
                } else {
                    0.5
                };
                let mut widget = flare_ui::number_field(&mut value).speed(step);
                if field.kind == FieldKind::Whole {
                    widget = widget.max_decimals(0);
                }
                let response = ui.add(widget);
                if response.changed() {
                    let text = if field.kind == FieldKind::Whole {
                        format!("{}", value.round() as i64)
                    } else {
                        value.to_string()
                    };
                    self.game.pending = Some(PendingField {
                        entity,
                        kind,
                        name: field.name,
                        value: text,
                    });
                }
                if (response.drag_stopped() || response.lost_focus())
                    && self.game.pending.as_ref().is_some_and(mine)
                {
                    commit = self.game.pending.take().map(|p| p.value);
                }
            }
            FieldKind::Toggle => {
                let mut on = shown == "true";
                if ui.checkbox(&mut on, "").changed() {
                    commit = Some(on.to_string());
                }
            }
            FieldKind::Choice(words) => {
                ComboBox::from_id_salt((entity, kind, field.name))
                    .selected_text(&field.value)
                    .show_ui(ui, |ui| {
                        for word in words {
                            if ui.selectable_label(field.value == *word, *word).clicked() {
                                commit = Some((*word).to_owned());
                            }
                        }
                    });
            }
            FieldKind::Text => {
                let mut text = shown;
                let response = ui.add(TextEdit::singleline(&mut text).desired_width(110.0));
                if response.changed() {
                    self.game.pending = Some(PendingField {
                        entity,
                        kind,
                        name: field.name,
                        value: text,
                    });
                }
                if response.lost_focus() && self.game.pending.as_ref().is_some_and(mine) {
                    commit = self.game.pending.take().map(|p| p.value);
                }
            }
        }
        if let Some(value) = commit {
            self.game_set_field(&PendingField {
                entity,
                kind,
                name: field.name,
                value,
            });
        }
    }
}
