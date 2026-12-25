//! The game panels: the Game pane is the scene view under the Play, Pause and Stop bar, and the
//! hierarchy, game assets, inspector and event sheet are panes of their own, so a workspace
//! arranges them as it arranges the drawing panels. A phone shows each as a sheet.

use egui::Ui;
use flare_game::Key;
use flare_ui::chrome;

use crate::workspace::Workspace;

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
    /// The Game pane: Play, Pause and Stop over the scene view, which is where the game runs.
    pub(crate) fn game_panel(&mut self, ui: &mut Ui) {
        self.game_tick(ui);
        self.game_transport(ui);
        ui.add_space(2.0);
        let height = ui.available_height();
        self.game_scene(ui, height);
    }

    /// The Hierarchy pane: the entities of the scene as a list.
    pub(crate) fn game_hierarchy_panel(&mut self, ui: &mut Ui) {
        let height = ui.available_height();
        self.game_entities(ui, height);
    }

    /// The Game Assets pane: the library's pictures and sounds, given to an entity.
    pub(crate) fn game_assets_panel(&mut self, ui: &mut Ui) {
        let height = ui.available_height();
        self.game_assets(ui, height);
    }

    /// The Inspector pane: the world's physics and the chosen entity's components.
    pub(crate) fn game_inspector_panel(&mut self, ui: &mut Ui) {
        let height = ui.available_height();
        self.game_inspector(ui, height);
    }

    /// The Events pane: the event sheet of the game.
    pub(crate) fn game_events_panel(&mut self, ui: &mut Ui) {
        let height = ui.available_height();
        self.game_events(ui, height);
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
}
