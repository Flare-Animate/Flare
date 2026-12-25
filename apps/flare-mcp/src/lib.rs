//! A Model Context Protocol server over stdio for one open Flare project.
//!
//! Agents get the same edit commands and validation as the UI: every change goes through an
//! `EditorSession`, so a failed batch changes nothing, edits are undoable, and nothing reaches
//! disk until `save`. Safety defaults: the server is read-only unless writing is allowed,
//! exports only go to a configured directory under a sanitized file name, and a mutating call
//! can carry `expected_revision` so an agent cannot overwrite changes it has not seen.
//!
//! The protocol itself (framing, initialization, schemas, dispatch) is `rmcp`'s; this crate is
//! the tools and the rules about who may call them.
#![forbid(unsafe_code)]

mod color;
mod ops;
mod params;
mod params_bend_edge;
mod params_brush;
mod params_combine;
mod params_draw_fill;
mod params_effects;
mod params_envelope;
mod params_erase;
mod params_export;
mod params_find;
mod params_game;
mod params_grow;
mod params_hints;
mod params_magnet;
mod params_mannequin;
mod params_move_corner;
mod params_pixels;
mod params_primitive;
mod params_rigs;
mod params_scripts;
mod params_shader;
mod params_shapes;
mod params_shortcuts;
mod params_smooth;
mod params_strokes;
mod params_timeline;
mod params_vector_erase;
mod params_video;
mod params_warp;
mod params_width;
mod saved_widths;
mod server;
mod tools;

pub use color::{parse_color, safe_file_name, safe_file_name_with, safe_name};
pub use server::{FlareServer, Permissions};
