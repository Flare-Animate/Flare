//! The Game panel's event sheet: what the game reacts to and what it does then, as rows read
//! from the components (`flare_tools::game::blocks`), a form that adds one, and the scripted run
//! with its digest.

use egui::{ComboBox, ScrollArea, TextEdit, Ui};
use flare_tools::game::{Block, BlockDo, BlockWhen, blocks};

use crate::workspace::Workspace;

const DESTROY: [&str; 3] = ["never", "visitor", "this"];

impl Workspace {
    fn game_block_text(&self, block: &Block) -> String {
        let when = match &block.when {
            BlockWhen::Start => tr!(self, "game-when-start"),
            BlockWhen::ZoneEntered => tr!(self, "game-when-zone"),
            BlockWhen::Action(name) => tr!(self, "game-when-action", &[("name", name)]),
            BlockWhen::Key(key) => tr!(self, "game-when-key", &[("key", key.name())]),
        };
        let does: Vec<String> = block
            .does
            .iter()
            .map(|d| match d {
                BlockDo::PlaySound(_) => tr!(self, "game-do-sound"),
                BlockDo::Spawn(id) => tr!(self, "game-do-spawn", &[("id", &id.to_string())]),
                BlockDo::CameraFollows => tr!(self, "game-do-camera"),
                BlockDo::Destroy(who) => tr!(self, "game-do-destroy", &[("who", who.name())]),
                BlockDo::Emit => tr!(self, "game-do-emit"),
                BlockDo::Move(speed) => tr!(self, "game-do-move", &[("speed", &speed.to_string())]),
            })
            .collect();
        format!("{when}: {}", does.join(", "))
    }

    pub(crate) fn game_events(&mut self, ui: &mut Ui, height: f32) {
        ScrollArea::vertical()
            .id_salt("game-events")
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.strong(tr!(self, "game-events"));
                let rows: Vec<(String, String)> = self
                    .document()
                    .game()
                    .map(|game| {
                        blocks(game)
                            .iter()
                            .map(|block| {
                                let owner = game
                                    .entity(block.owner)
                                    .map_or_else(String::new, |e| e.name().to_owned());
                                (owner, self.game_block_text(block))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                if rows.is_empty() {
                    ui.weak(tr!(self, "game-events-empty"));
                }
                for (owner, text) in rows {
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(owner);
                        ui.label(text);
                    });
                }
                if self.game.selected.is_some() {
                    ui.separator();
                    self.game_block_form(ui);
                }
                ui.separator();
                self.game_script_run(ui);
            });
    }

    fn game_block_form(&mut self, ui: &mut Ui) {
        let (zone, action, follow) = (
            tr!(self, "game-block-zone"),
            tr!(self, "game-block-action"),
            tr!(self, "game-block-follow"),
        );
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.game.block_on_zone, true, zone);
            ui.selectable_value(&mut self.game.block_on_zone, false, action);
            if !self.game.block_on_zone {
                let hint = tr!(self, "game-block-action-name");
                ui.add(
                    TextEdit::singleline(&mut self.game.block_action)
                        .hint_text(hint)
                        .desired_width(90.0),
                );
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(tr!(self, "game-block-destroy"));
            ComboBox::from_id_salt("game-block-destroy")
                .selected_text(DESTROY[self.game.block_destroy.min(2)])
                .show_ui(ui, |ui| {
                    for (i, word) in DESTROY.iter().enumerate() {
                        ui.selectable_value(&mut self.game.block_destroy, i, *word);
                    }
                });
            ui.checkbox(&mut self.game.block_follow, follow);
        });
        let ready = self.game.block_on_zone || !self.game.block_action.trim().is_empty();
        if ui
            .add_enabled(ready, egui::Button::new(tr!(self, "game-block-add")))
            .clicked()
        {
            self.game_add_block();
        }
    }

    /// A run under scripted input, reporting its digest: the same run `flare game run` makes.
    fn game_script_run(&mut self, ui: &mut Ui) {
        ui.label(tr!(self, "game-script-label"));
        let hint = tr!(self, "game-script");
        ui.add(
            TextEdit::singleline(&mut self.game.script)
                .hint_text(hint)
                .desired_width(f32::INFINITY),
        );
        ui.horizontal_wrapped(|ui| {
            ui.label(tr!(self, "game-frames"));
            ui.add(
                flare_ui::number_field(&mut self.game.frames)
                    .range(1..=super::game::MAX_RUN_FRAMES),
            );
            if ui.button(tr!(self, "game-run")).clicked() {
                self.game_run();
            }
        });
        if let Some(text) = &self.game.last_run {
            ui.label(text);
        }
    }
}
