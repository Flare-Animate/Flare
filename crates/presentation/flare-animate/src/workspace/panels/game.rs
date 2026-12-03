//! The Game panel's state and edits. The panel is a small game-engine editor: a scene view of the
//! entities, an entity list, an inspector, an asset list, an event sheet and Play, Pause and Stop
//! over a live run (see `game_layout`). Every edit is `flare_tools::game`'s, the same `flare game`
//! and the MCP server make, so each is one undo step and the library refuses what is not valid.

use std::collections::HashMap;

use flare_core::SymbolId;
use flare_game::{ComponentKind, EntityId, parse_fields};
use flare_tools::game::{self as model, LiveRun, Template};

use crate::workspace::Workspace;

/// The sections the panel shows one at a time when it is too narrow for all of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum GameTab {
    #[default]
    Scene,
    Entities,
    Inspector,
    Assets,
    Events,
}

impl GameTab {
    pub(crate) const ALL: [GameTab; 5] = [
        GameTab::Scene,
        GameTab::Entities,
        GameTab::Inspector,
        GameTab::Assets,
        GameTab::Events,
    ];
}

/// An entity being dragged in the scene view: where it will land when let go.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Drag {
    pub(crate) entity: EntityId,
    /// Which axis it is held to: the arrow handle that was grabbed, or none for both.
    pub(crate) axis: Option<Axis>,
    pub(crate) from: (f64, f64),
    pub(crate) to: (f64, f64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Axis {
    X,
    Y,
}

/// A field of the inspector that has been changed and is waiting for the drag or typing to end.
#[derive(Clone, Debug)]
pub(crate) struct PendingField {
    pub(crate) entity: EntityId,
    pub(crate) kind: ComponentKind,
    pub(crate) name: &'static str,
    pub(crate) value: String,
}

/// What the panel remembers while it is open.
pub(crate) struct GamePanel {
    pub(crate) selected: Option<EntityId>,
    pub(crate) tab: GameTab,
    pub(crate) new_name: String,
    pub(crate) template: Template,
    pub(crate) kind: ComponentKind,
    pub(crate) frames: u32,
    /// Input for the run, one frame per `;`-separated part.
    pub(crate) script: String,
    /// Gravity as edited, applied when the drag or typing is done.
    pub(crate) gravity: Option<(f64, f64)>,
    /// What the last scripted run said.
    pub(crate) last_run: Option<String>,
    /// The game being played in the scene view, and whether it is stepping.
    pub(crate) live: Option<LiveRun>,
    pub(crate) playing: bool,
    /// Time not yet turned into steps.
    pub(crate) owed: f32,
    /// The scene view's pan in points and zoom.
    pub(crate) pan: egui::Vec2,
    pub(crate) zoom: f32,
    pub(crate) drag: Option<Drag>,
    pub(crate) pending: Option<PendingField>,
    pub(crate) textures: HashMap<SymbolId, (u64, egui::TextureHandle)>,
    /// The event block being made.
    pub(crate) block_action: String,
    pub(crate) block_on_zone: bool,
    pub(crate) block_destroy: usize,
    pub(crate) block_follow: bool,
}

impl Default for GamePanel {
    fn default() -> Self {
        Self {
            selected: None,
            tab: GameTab::default(),
            new_name: String::new(),
            template: Template::Empty,
            kind: ComponentKind::ALL[0],
            frames: 60,
            script: String::new(),
            gravity: None,
            last_run: None,
            live: None,
            playing: false,
            owed: 0.0,
            pan: egui::vec2(24.0, 24.0),
            zoom: 1.0,
            drag: None,
            pending: None,
            textures: HashMap::new(),
            block_action: String::new(),
            block_on_zone: true,
            block_destroy: 0,
            block_follow: false,
        }
    }
}

/// The most frames one scripted run in the panel steps, so a click cannot hold the window.
pub(crate) const MAX_RUN_FRAMES: u32 = 600;

/// The most textures the scene view keeps of library symbols.
pub(crate) const MAX_TEXTURES: usize = 64;

impl Workspace {
    pub(super) fn game_failed(&mut self, error: impl std::fmt::Display) {
        self.report(tr!(self, "game-cannot", &[("error", &error.to_string())]));
    }

    pub(super) fn game_edit(&mut self, commands: Vec<flare_commands::Command>) -> bool {
        match self.active_mut().apply_labeled(commands, "Edit the game") {
            Ok(()) => true,
            Err(error) => {
                self.game_failed(error);
                false
            }
        }
    }

    /// Adds an entity called `name` at a free place in the scene and chooses it.
    pub(crate) fn game_add_entity(&mut self, name: &str) {
        let template = self.game.template;
        self.game_add_template(template, name);
    }

    /// Adds an entity made from `template`, drawing the chosen symbol of the library when one is
    /// given, staggered so a new one does not hide the last.
    pub(crate) fn game_add_template(&mut self, template: Template, name: &str) {
        self.game_add_template_with(template, name, None);
    }

    pub(crate) fn game_add_template_with(
        &mut self,
        template: Template,
        name: &str,
        symbol: Option<SymbolId>,
    ) {
        let count = self.document().game().map_or(0, |g| g.len()) as f64;
        let (x, y) = (40.0 + 24.0 * (count % 10.0), 40.0 + 24.0 * (count % 10.0));
        match model::add_from_template(self.document(), template, name.trim(), x, y, symbol) {
            Ok((id, commands)) => {
                if self.game_edit(commands) {
                    self.game.selected = Some(id);
                }
            }
            Err(error) => self.game_failed(error),
        }
    }

    /// Sets the component `kind` of the chosen entity from `name=value` words.
    pub(crate) fn game_set_component(&mut self, kind: ComponentKind, fields: &str) {
        let Some(entity) = self.game.selected else {
            return;
        };
        let tokens: Vec<&str> = fields.split_whitespace().collect();
        match parse_fields(&tokens)
            .and_then(|fields| model::set_component(entity, kind.name(), &fields))
        {
            Ok(commands) => {
                self.game_edit(commands);
            }
            Err(error) => self.game_failed(error),
        }
    }

    pub(crate) fn game_remove_component(&mut self, kind: ComponentKind) {
        let Some(entity) = self.game.selected else {
            return;
        };
        match model::remove_component(entity, kind.name()) {
            Ok(commands) => {
                self.game_edit(commands);
            }
            Err(error) => self.game_failed(error),
        }
    }

    pub(crate) fn game_remove_entity(&mut self) {
        if let Some(entity) = self.game.selected.take() {
            self.game_edit(model::remove_entity(entity));
        }
    }

    pub(crate) fn game_set_gravity(&mut self, x: f64, y: f64) {
        self.game_edit(model::set_gravity(x, y));
    }

    /// Moves an entity to a place in the scene: one undo step.
    pub(crate) fn game_move(&mut self, entity: EntityId, x: f64, y: f64) {
        let Some(game) = self.document().game() else {
            return;
        };
        match model::move_to(game, entity, x, y) {
            Ok(commands) => {
                self.game_edit(commands);
            }
            Err(error) => self.game_failed(error),
        }
    }

    /// Gives the chosen entity a picture from the library, or takes it away with `None`.
    pub(crate) fn game_set_symbol(&mut self, symbol: Option<SymbolId>) {
        if let Some(entity) = self.game.selected {
            self.game_edit(model::set_symbol(entity, symbol));
        }
    }

    /// Sets one field of one of the chosen entity's components.
    pub(crate) fn game_set_field(&mut self, edit: &PendingField) {
        let Some(game) = self.document().game() else {
            return;
        };
        match model::set_field(game, edit.entity, edit.kind, edit.name, &edit.value) {
            Ok(commands) => {
                self.game_edit(commands);
            }
            Err(error) => self.game_failed(error),
        }
    }

    /// Adds an event block to the chosen entity from the panel's block form.
    pub(crate) fn game_add_block(&mut self) {
        let Some(entity) = self.game.selected else {
            return;
        };
        let when = if self.game.block_on_zone {
            "zone".to_owned()
        } else {
            format!("action:{}", self.game.block_action.trim())
        };
        let destroy = ["never", "visitor", "this"][self.game.block_destroy.min(2)];
        match model::add_block(
            self.document(),
            entity,
            &when,
            destroy,
            self.game.block_follow,
        ) {
            Ok(commands) => {
                self.game_edit(commands);
            }
            Err(error) => self.game_failed(error),
        }
    }

    /// Starts the live run, or carries on after a pause.
    pub(crate) fn game_play(&mut self) {
        if self.game.live.is_none() {
            let fps = self.document().frame_rate().per_second();
            match LiveRun::start(self.document(), fps) {
                Ok(run) => self.game.live = Some(run),
                Err(error) => {
                    self.game_failed(error);
                    return;
                }
            }
        }
        self.game.playing = true;
    }

    pub(crate) fn game_pause(&mut self) {
        self.game.playing = false;
    }

    /// Ends the live run; the entities are where the description puts them again.
    pub(crate) fn game_stop(&mut self) {
        self.game.playing = false;
        self.game.live = None;
        self.game.owed = 0.0;
    }

    /// Steps the game for the panel's frames at the document's rate under the panel's script and
    /// keeps what it says.
    pub(crate) fn game_run(&mut self) {
        let fps = self.document().frame_rate().per_second();
        let frames = self.game.frames.clamp(1, MAX_RUN_FRAMES);
        let script = self.game.script.trim();
        let script = (!script.is_empty()).then_some(script);
        match model::run(self.document(), fps, frames, script) {
            Ok(playback) => {
                let (n, events, digest) = (
                    playback.frames.to_string(),
                    playback.events.len().to_string(),
                    format!("{:016x}", playback.digest),
                );
                self.game.last_run = Some(tr!(
                    self,
                    "game-ran",
                    &[("frames", &n), ("events", &events), ("digest", &digest)]
                ));
            }
            Err(error) => self.game_failed(error),
        }
    }
}
