//! Arguments of the Find and Replace tools: the same query shape for searching and replacing.

use schemars::JsonSchema;
use serde::Deserialize;

/// What to find, and where.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct FindQuery {
    /// What to find: "text" (the default), "font", "color" or "symbol".
    pub kind: Option<String>,
    /// The word or pattern, font family, color (RRGGBB or RRGGBBAA), or symbol id or name.
    pub query: String,
    /// "scene" (the default: the current scene and the symbols it uses) or "document" (every
    /// scene and every symbol in the library).
    pub scope: Option<String>,
    /// Zero-based index of the scene the search starts from; defaults to 0.
    pub scene: Option<u32>,
    /// Text only: match case.
    pub match_case: Option<bool>,
    /// Text only: match whole words only.
    pub whole_word: Option<bool>,
    /// Text only: treat the query as a regular expression.
    pub regex: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct FindSearch {
    #[serde(flatten)]
    pub find: FindQuery,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct FindReplace {
    #[serde(flatten)]
    pub find: FindQuery,
    /// What to put in place of what was found: words (with `$1` and `${name}` for regular
    /// expression groups), a font family, a color as RRGGBB or RRGGBBAA, or a symbol id or name.
    pub replacement: String,
    /// Replace only the hit at this zero-based index of `find_search`; every hit when omitted.
    pub only: Option<u32>,
    /// Fail unless the project is at this revision (from get_info).
    pub expected_revision: Option<u64>,
}
