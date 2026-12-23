//! Find and Replace, after Animate's Edit > Find and Replace and AniCraft's `find` engine
//! (`storytold/anicraft`, MIT OR Apache-2.0): text (in text objects and layer names), fonts,
//! colours (fills, gradient stops and strokes) and symbols, in the current scene with the
//! symbols it uses or across the whole document.
//!
//! Text is matched with the `regex` crate, whose engine runs in time linear in the text and
//! refuses patterns that compile too large, so no pattern can hang the editor. Plain text,
//! whole words and case are the same engine with an escaped pattern. Replacement planning
//! produces commands that apply as one undo step; reshaping text needs a callback so this crate
//! stays free of font shaping, and the command line, the MCP server and the window each supply
//! one on their own side.

mod query;
mod replace;
mod replace_fill;
mod search;

pub use query::{
    Field, FindError, Kind, MAX_QUERY_CHARS, Query, Scope, TextOptions, Where, With,
    field_from_key, kind_from_key, scope_from_key,
};
pub use replace::{ReplaceReport, ReplaceWhich, Replacement, replace};
pub use search::{Hit, Hits, MAX_HITS, Target, search, timeline_of};

#[cfg(test)]
mod tests;
