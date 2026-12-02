//! The Game panel's entity list (the scene hierarchy; a game is flat, so it is a list) and its
//! asset list (the library's symbols, which an entity draws).

use egui::{ComboBox, ScrollArea, TextEdit, Ui, vec2};
use flare_core::SymbolId;
use flare_game::EntityId;
use flare_tools::game::Template;
use flare_ui::theme;

use crate::workspace::Workspace;

const THUMB: f32 = 24.0;

fn template_key(template: Template) -> &'static str {
    match template {
        Template::Empty => "game-template-empty",
        Template::Player => "game-template-player",
        Template::Platform => "game-template-platform",
        Template::Ball => "game-template-ball",
        Template::Coin => "game-template-coin",
        Template::Zone => "game-template-zone",
        Template::Camera => "game-template-camera",
    }
}

impl Workspace {
    pub(crate) fn game_entities(&mut self, ui: &mut Ui, height: f32) {
        ui.strong(tr!(self, "game-entities"));
        let name_hint = tr!(self, "game-entity-name");
        ui.horizontal_wrapped(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.game.new_name)
                    .hint_text(name_hint)
                    .desired_width(90.0),
            );
            let shown = self.tr(template_key(self.game.template));
            ComboBox::from_id_salt("game-template")
                .selected_text(shown)
                .width(80.0)
                .show_ui(ui, |ui| {
                    for template in Template::ALL {
                        let label = self.tr(template_key(template));
                        ui.selectable_value(&mut self.game.template, template, label);
                    }
                });
            let ready = !self.game.new_name.trim().is_empty();
            if ui
                .add_enabled(ready, egui::Button::new(tr!(self, "game-add-entity")))
                .clicked()
            {
                let name = std::mem::take(&mut self.game.new_name);
                self.game_add_entity(&name);
            }
        });
        let entities: Vec<(EntityId, String, usize)> = self
            .document()
            .game()
            .map(|g| {
                g.entities()
                    .map(|e| (e.id(), e.name().to_owned(), e.components().count()))
                    .collect()
            })
            .unwrap_or_default();
        if self
            .game
            .selected
            .is_some_and(|id| !entities.iter().any(|(e, _, _)| *e == id))
        {
            self.game.selected = None;
        }
        ScrollArea::vertical()
            .id_salt("game-entities")
            .max_height((height - 56.0).max(40.0))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if entities.is_empty() {
                    ui.weak(tr!(self, "game-empty"));
                }
                for (id, name, parts) in &entities {
                    let selected = self.game.selected == Some(*id);
                    let label = format!("{name}  #{id}  ({parts})");
                    if ui.selectable_label(selected, label).clicked() {
                        self.game.selected = Some(*id);
                    }
                }
            });
    }

    pub(crate) fn game_assets(&mut self, ui: &mut Ui, height: f32) {
        ui.strong(tr!(self, "game-assets"));
        ui.horizontal_wrapped(|ui| {
            ui.weak(tr!(self, "game-assets-hint"));
        });
        let has_choice = self.game.selected.is_some();
        if ui
            .add_enabled(
                has_choice,
                egui::Button::new(tr!(self, "game-assets-clear")),
            )
            .clicked()
        {
            self.game_set_symbol(None);
        }
        let symbols: Vec<(SymbolId, String)> = self
            .document()
            .symbols()
            .iter()
            .map(|s| (s.id(), s.name().to_owned()))
            .collect();
        let chosen = self.game.selected.and_then(|id| {
            self.document()
                .game()
                .and_then(|g| g.entity(id))
                .and_then(|e| e.symbol())
        });
        let ctx = ui.ctx().clone();
        ScrollArea::vertical()
            .id_salt("game-assets")
            .max_height((height - 56.0).max(40.0))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if symbols.is_empty() {
                    ui.weak(tr!(self, "game-assets-empty"));
                }
                for (id, name) in symbols {
                    let texture = self.game_texture(&ctx, id);
                    let picked = ui
                        .horizontal(|ui| {
                            match texture {
                                Some(texture) => {
                                    ui.add(
                                        egui::Image::new((texture, vec2(THUMB, THUMB)))
                                            .max_size(vec2(THUMB, THUMB)),
                                    );
                                }
                                None => {
                                    ui.add_space(THUMB);
                                }
                            }
                            ui.selectable_label(chosen == Some(id), name.clone())
                                .on_hover_text(tr!(self, "game-assets-hint"))
                                .clicked()
                        })
                        .inner;
                    if picked {
                        if has_choice {
                            self.game_set_symbol(Some(id));
                        } else {
                            let template = Template::Empty;
                            self.game_add_template_with(template, &name, Some(id));
                        }
                    }
                }
            });
        ui.add_space(2.0);
        ui.label(
            egui::RichText::new(tr!(self, "game-keys-hint"))
                .color(theme::text_disabled())
                .size(10.0),
        );
    }
}
