//! The Game panel's arrangement: the Play, Pause and Stop bar over the sections, which sit side by
//! side when there is room (entities and assets, the scene over the events, the inspector) and
//! one at a time under a segmented switch when there is not, as on a phone.

use egui::{Rect, Sense, Ui, UiBuilder, pos2, vec2};
use flare_game::Key;
use flare_ui::chrome;

use super::game::GameTab;
use crate::workspace::Workspace;

/// The width at which the sections go side by side.
pub(crate) const WIDE: f32 = 700.0;
const LEFT: f32 = 190.0;
const RIGHT: f32 = 250.0;
const GAP: f32 = 6.0;
/// The tallest a section is made, in points, when the room below it has no end.
const MAX_SECTION: f32 = 640.0;
const ICON: f32 = 16.0;
/// The most steps one drawn frame may catch up on, so a stall does not run the game in a burst.
const MAX_CATCH_UP: u32 = 4;

/// The keys a person can hold to play, read from the keyboard.
fn held_keys(ui: &Ui) -> Vec<Key> {
    if ui.ctx().egui_wants_keyboard_input() {
        return Vec::new();
    }
    ui.input(|i| {
        [
            (egui::Key::ArrowLeft, Key::Left),
            (egui::Key::ArrowRight, Key::Right),
            (egui::Key::ArrowUp, Key::Up),
            (egui::Key::ArrowDown, Key::Down),
            (egui::Key::Space, Key::Space),
            (egui::Key::Enter, Key::Enter),
        ]
        .into_iter()
        .filter(|(egui_key, _)| i.key_down(*egui_key))
        .map(|(_, key)| key)
        .collect()
    })
}

impl Workspace {
    pub(crate) fn game_panel(&mut self, ui: &mut Ui) {
        self.game_tick(ui);
        self.game_transport(ui);
        ui.add_space(2.0);
        if ui.available_width() >= WIDE {
            self.game_wide(ui);
        } else {
            self.game_narrow(ui);
        }
    }

    /// Steps the live run for the time that has passed, under the keys held.
    fn game_tick(&mut self, ui: &Ui) {
        if !self.game.playing || self.game.live.is_none() {
            return;
        }
        let fps = self.document().frame_rate().per_second();
        let step = (1.0 / fps) as f32;
        self.game.owed += ui.input(|i| i.stable_dt).min(0.25);
        let keys = held_keys(ui);
        let mut steps = 0;
        let mut failed = None;
        while self.game.owed >= step && steps < MAX_CATCH_UP {
            self.game.owed -= step;
            steps += 1;
            if let Some(run) = self.game.live.as_mut()
                && let Err(error) = run.step(&keys)
            {
                failed = Some(error);
                break;
            }
        }
        if steps == MAX_CATCH_UP {
            self.game.owed = 0.0;
        }
        match failed {
            Some(error) => {
                self.game_stop();
                self.game_failed(error);
            }
            None => ui.ctx().request_repaint(),
        }
    }

    /// Play or Pause, Stop, and what the run is doing.
    fn game_transport(&mut self, ui: &mut Ui) {
        let (play, pause, stop) = (
            tr!(self, "game-play"),
            tr!(self, "game-pause"),
            tr!(self, "game-stop"),
        );
        let (playing, live) = (self.game.playing, self.game.live.is_some());
        ui.horizontal_wrapped(|ui| {
            let (icon, hint) = if playing {
                ("transport-pause", &pause)
            } else {
                ("transport-play", &play)
            };
            if chrome::icon_button(ui, icon, ICON, playing, true, hint).clicked() {
                if playing {
                    self.game_pause();
                } else {
                    self.game_play();
                }
            }
            if chrome::icon_button(ui, "transport-stop", ICON, false, live, &stop).clicked() {
                self.game_stop();
            }
            let status = match &self.game.live {
                Some(run) if playing => tr!(
                    self,
                    "game-running",
                    &[
                        ("frame", &run.frames().to_string()),
                        ("events", &run.events().count().to_string()),
                    ]
                ),
                Some(run) => tr!(self, "game-paused", &[("frame", &run.frames().to_string())]),
                None => tr!(self, "game-stopped"),
            };
            ui.weak(status);
        });
    }

    /// The sections side by side.
    fn game_wide(&mut self, ui: &mut Ui) {
        let mut full = ui.available_rect_before_wrap();
        full.max.y = full.max.y.min(full.min.y + MAX_SECTION);
        ui.allocate_rect(full, Sense::hover());
        let left = Rect::from_min_size(full.min, vec2(LEFT, full.height()));
        let right = Rect::from_min_max(pos2(full.max.x - RIGHT, full.min.y), full.max);
        let mid = Rect::from_min_max(
            pos2(left.max.x + GAP, full.min.y),
            pos2(right.min.x - GAP, full.max.y),
        );
        ui.scope_builder(UiBuilder::new().max_rect(left), |ui| {
            let half = (left.height() * 0.55).max(80.0);
            self.game_entities(ui, half);
            ui.separator();
            self.game_assets(ui, (left.height() - half - 12.0).max(60.0));
        });
        ui.scope_builder(UiBuilder::new().max_rect(mid), |ui| {
            let scene = (mid.height() * 0.6).max(160.0);
            self.game_scene(ui, scene);
            ui.separator();
            self.game_events(ui, (mid.height() - scene - 12.0).max(60.0));
        });
        ui.scope_builder(UiBuilder::new().max_rect(right), |ui| {
            self.game_inspector(ui, right.height());
        });
    }

    /// One section at a time.
    fn game_narrow(&mut self, ui: &mut Ui) {
        let labels: Vec<String> = GameTab::ALL
            .iter()
            .map(|tab| {
                self.tr(match tab {
                    GameTab::Scene => "game-tab-scene",
                    GameTab::Entities => "game-tab-entities",
                    GameTab::Inspector => "game-tab-inspector",
                    GameTab::Assets => "game-tab-assets",
                    GameTab::Events => "game-tab-events",
                })
            })
            .collect();
        let names: Vec<&str> = labels.iter().map(String::as_str).collect();
        let chosen = GameTab::ALL
            .iter()
            .position(|t| *t == self.game.tab)
            .unwrap_or(0);
        if let Some(index) = chrome::segmented(ui, &names, chosen) {
            self.game.tab = GameTab::ALL[index];
        }
        ui.add_space(4.0);
        // Inside a scrolling flyout the height is unbounded, so it is capped; the panel scrolls.
        let height = ui.available_height().clamp(180.0, MAX_SECTION);
        match self.game.tab {
            GameTab::Scene => self.game_scene(ui, height),
            GameTab::Entities => self.game_entities(ui, height),
            GameTab::Inspector => self.game_inspector(ui, height),
            GameTab::Assets => self.game_assets(ui, height),
            GameTab::Events => self.game_events(ui, height),
        }
    }
}
