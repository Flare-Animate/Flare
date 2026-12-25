//! The dockable workspace layout: which panels exist and how they are arranged.
#![forbid(unsafe_code)]
//!
//! Panels have stable identities (`Pane`), never translated titles, so a saved layout keeps
//! working when labels change. A layout read from disk is untrusted: it is size-capped and
//! must contain every panel exactly once, otherwise it is rejected and the default is used.
//! The workspace never depends on a saved layout being present or valid.

use serde::{Deserialize, Serialize};
use thiserror::Error;

mod arrange;
mod floating;
mod fold;
mod layout;
mod migrate;
mod resize;
mod workspaces;

pub use arrange::{
    DEFAULT_SIDE, DEFAULT_STRIP, Plan, TIMELINE_SHARE, arrange, arrangement, simplification,
    stack_lone_panels,
};
pub use floating::{FLOAT_AT, FLOAT_SIZE};
pub use fold::{FoldSizes, FoldWay, Folds, Hidden, stack_of};
pub use layout::{Floating, Layout, check, default_layout, from_json, to_json};
pub use resize::{
    MIN_STAGE_SIDE, MIN_TIMELINE, MIN_TOOL_STRIP, keep_panel_sizes, too_small_for_panels,
};
pub use workspaces::{
    Custom, MAX_CUSTOM, MAX_NAME_CHARS, MAX_WORKSPACES_BYTES, Preset, WorkspaceId, Workspaces,
    workspaces_from_json, workspaces_to_json,
};

/// Largest layout file accepted.
pub const MAX_LAYOUT_BYTES: usize = 256 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Pane {
    Tools,
    Stage,
    Library,
    Layers,
    Timeline,
    Properties,
    Color,
    Align,
    Transform,
    History,
    /// The size and position of the selection, and what is under the pointer.
    Info,
    /// Messages from the last actions: errors and refusals that the status bar shows once.
    Output,
    /// Per-property graphs for a tween: the Motion Editor.
    MotionEditor,
    /// Find and Replace across text, fonts, colors and symbols.
    FindReplace,
    /// The movie as a tree: scenes, layers, keyframes and what they hold, and the symbols.
    MovieExplorer,
    /// Shared and external libraries.
    Assets,
    /// The web-safe colors, greys and the person's own swatches.
    Swatches,
    /// The posable figure to draw from.
    Mannequin,
    /// The active layer's effects as a node graph, with the chosen node's settings.
    Effects,
    /// The document's named shader graphs: import, export, remove, with a small picture of each.
    Shaders,
    /// The skeleton rig of a library symbol: bones and keyed poses, kept in the project.
    Rigs,
    /// The project's stop-motion session: frames from picture files, holds, laid on a layer.
    StopMotion,
    /// The game's scene view and its Play, Pause and Stop bar.
    Game,
    /// The game's entities as a list, the scene's hierarchy.
    GameHierarchy,
    /// The game's own assets: the library's pictures and sounds to give an entity.
    GameAssets,
    /// The chosen entity's components and the world's physics (gravity).
    GameInspector,
    /// The game's event sheet: what happens when something starts, enters or is pressed.
    GameEvents,
    /// Each layer's depth behind the stage, and the camera's parallax (Animate's Layer Depth).
    LayerDepth,
}

impl Pane {
    pub const ALL: [Pane; 28] = [
        Pane::Tools,
        Pane::Stage,
        Pane::Library,
        Pane::Layers,
        Pane::Timeline,
        Pane::Properties,
        Pane::Color,
        Pane::Align,
        Pane::Transform,
        Pane::History,
        Pane::Info,
        Pane::Output,
        Pane::MotionEditor,
        Pane::FindReplace,
        Pane::MovieExplorer,
        Pane::Assets,
        Pane::Swatches,
        Pane::Mannequin,
        Pane::Effects,
        Pane::Shaders,
        Pane::Rigs,
        Pane::StopMotion,
        Pane::Game,
        Pane::GameHierarchy,
        Pane::GameAssets,
        Pane::GameInspector,
        Pane::GameEvents,
        Pane::LayerDepth,
    ];

    /// The icon of the panel in the strip at the right edge, for the panels that can be kept
    /// there.
    pub fn rail_icon(self) -> Option<&'static str> {
        Some(match self {
            Self::Properties => "panel-properties",
            Self::Library => "panel-library",
            Self::Layers => "panel-layers",
            Self::Color => "panel-color",
            Self::Align => "panel-align",
            Self::Transform => "panel-transform",
            Self::History => "panel-history",
            Self::Info => "panel-info",
            Self::MotionEditor => "panel-motion-editor",
            Self::FindReplace => "panel-find",
            Self::MovieExplorer => "panel-explorer",
            Self::Assets => "panel-assets",
            Self::Swatches => "panel-swatches",
            Self::Mannequin => "panel-mannequin",
            Self::Effects => "panel-effects",
            Self::Shaders => "panel-shaders",
            Self::Rigs => "panel-rigs",
            Self::StopMotion => "panel-stop-motion",
            Self::Game => "panel-game",
            Self::GameHierarchy => "panel-game-hierarchy",
            Self::GameAssets => "panel-game-assets",
            Self::GameInspector => "panel-game-inspector",
            Self::GameEvents => "panel-game-events",
            Self::LayerDepth => "panel-layer-depth",
            Self::Tools | Self::Stage | Self::Timeline | Self::Output => return None,
        })
    }

    /// Whether the panel can be kept as an icon in the strip. The tool strip, the stage, the
    /// timeline and the output are the frame of the workspace and stay docked.
    pub fn can_collapse(self) -> bool {
        self.rail_icon().is_some()
    }

    /// Whether the panel can be hidden in its place, so the stage takes its room: the timeline and
    /// the output, which have no icon to collapse to. Someone who only draws has no use for them,
    /// as Animate's Window > Timeline turns its timeline off.
    pub fn can_hide(self) -> bool {
        matches!(self, Self::Timeline | Self::Output)
    }

    /// Whether the panel is shown under a tab, which carries its name, its collapse or hide
    /// button and the handle to drag it by: every panel but the tool strip and the stage, the
    /// frame of the workspace, which use their whole area.
    pub fn has_tab(self) -> bool {
        !matches!(self, Self::Tools | Self::Stage)
    }

    /// The key of the panel's name in the interface's language.
    pub fn key(self) -> &'static str {
        match self {
            Self::Tools => "pane-tools",
            Self::Stage => "pane-stage",
            Self::Library => "pane-library",
            Self::Layers => "pane-layers",
            Self::Timeline => "pane-timeline",
            Self::Properties => "pane-properties",
            Self::Color => "pane-color",
            Self::Align => "pane-align",
            Self::Transform => "pane-transform",
            Self::History => "pane-history",
            Self::Info => "pane-info",
            Self::Output => "pane-output",
            Self::MotionEditor => "pane-motion-editor",
            Self::FindReplace => "pane-find-replace",
            Self::MovieExplorer => "pane-movie-explorer",
            Self::Assets => "pane-assets",
            Self::Swatches => "pane-swatches",
            Self::Mannequin => "pane-mannequin",
            Self::Effects => "pane-effects",
            Self::Shaders => "pane-shaders",
            Self::Rigs => "pane-rigs",
            Self::StopMotion => "pane-stop-motion",
            Self::Game => "pane-game",
            Self::GameHierarchy => "pane-game-hierarchy",
            Self::GameAssets => "pane-game-assets",
            Self::GameInspector => "pane-game-inspector",
            Self::GameEvents => "pane-game-events",
            Self::LayerDepth => "pane-layer-depth",
        }
    }

    /// The panel's name in English, for messages that are not in a person's language.
    pub fn title(self) -> &'static str {
        match self {
            Self::Tools => "Tools",
            Self::Stage => "Stage",
            Self::Library => "Library",
            Self::Layers => "Layers",
            Self::Timeline => "Timeline",
            Self::Properties => "Properties",
            Self::Color => "Color",
            Self::Align => "Align",
            Self::Transform => "Transform",
            Self::History => "History",
            Self::Info => "Info",
            Self::Output => "Output",
            Self::MotionEditor => "Motion Editor",
            Self::FindReplace => "Find and Replace",
            Self::MovieExplorer => "Movie Explorer",
            Self::Assets => "Assets",
            Self::Swatches => "Swatches",
            Self::Mannequin => "Mannequin",
            Self::Effects => "Effects",
            Self::Shaders => "Shaders",
            Self::Rigs => "Rigs",
            Self::StopMotion => "Stop Motion",
            Self::Game => "Game",
            Self::GameHierarchy => "Hierarchy",
            Self::GameAssets => "Game Assets",
            Self::GameInspector => "Inspector",
            Self::GameEvents => "Events",
            Self::LayerDepth => "Layer Depth",
        }
    }
}

#[derive(Debug, Error)]
pub enum LayoutError {
    #[error("the layout is larger than {MAX_LAYOUT_BYTES} bytes")]
    TooLarge,
    #[error("the layout could not be read: {0}")]
    Parse(#[from] serde_json::Error),
    #[error("the layout is not usable: {0}")]
    Invalid(String),
}

pub(crate) const TREE_ID: &str = "flare_workspace_layout";

#[cfg(test)]
mod tests;

#[cfg(test)]
mod hide_tests;

#[cfg(test)]
mod stack_tests;
