//! The modern Animate-style workspace, built on egui.
//!
//! This crate owns presentation state and interaction only. It has no windowing or GPU
//! code (the desktop shell supplies that) and mutates the document exclusively through
//! `flare-commands` commands, so UI gestures and the CLI share the same semantics.
//! A drag-to-draw gesture is tool state until it is released; Escape cancels it.
#![forbid(unsafe_code)]

#[macro_use]
mod macros;
#[cfg(test)]
mod icon_names;
#[cfg(test)]
mod no_literal_text;
mod workspace;

pub use flare_as3::{Movie, ScriptError};
pub use flare_dock::{LayoutError, MAX_LAYOUT_BYTES, Pane};
/// The endings a pen-profile picker offers and the largest profile file.
pub use flare_import::brushes::{
    MAX_OWNED_BYTES as MAX_BRUSH_PROFILE_FILE_BYTES, PROFILE_EXTENSIONS,
};
pub use flare_import::{MAX_SHADER_GRAPH_FILE_BYTES, SEQUENCE_EXTENSIONS, read_sequence_files};
/// The pictures the Mannequin panel poses from: the endings a picker offers and the largest file.
pub use flare_import::{
    MAX_STILL_BYTES as MAX_REFERENCE_BYTES, STILL_EXTENSIONS as REFERENCE_EXTENSIONS,
};
/// The pictures File > Import > Import Image offers, and the largest one it reads.
pub use flare_import::{
    MAX_STILL_BYTES as MAX_PICTURE_BYTES, STILL_EXTENSIONS as PICTURE_EXTENSIONS,
};
pub use flare_input::PenFeed;
pub use flare_mannequin::MAX_MODEL_FILE_BYTES as MAX_MANNEQUIN_MODEL_BYTES;
pub use workspace::{
    AudioEvent, DialogRequest, FrameOp, IMPORT_INTO_EXTENSIONS, MAX_IMPORT_INTO_BYTES,
    MAX_ONION_FRAMES, MAX_PREFERENCES_BYTES, MIN_WINDOW_SIZE, OnionSkin, Pictures, Preferences,
    PresenceSupport, PublishSettings, Tool, WindowRequest, Workspace, decode_stop_motion_pictures,
    onion_ghosts,
};
