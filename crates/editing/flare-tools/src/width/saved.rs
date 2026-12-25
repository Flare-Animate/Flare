//! Saved width profiles: a profile the person names and keeps, so the Width tool, the command line
//! and the MCP server can give a stroke it again. They are kept in the preferences, as the
//! person's own settings are (`preferences.json` beside the other settings on the desktop; the
//! browser's storage in the browser), not in a document, so they travel with the person and not
//! with a project. A saved profile is its points (time, left and right factors), by name.

use flare_document::{WidthPoint, WidthProfile};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

/// Most profiles one person keeps.
pub const MAX_SAVED_PROFILES: usize = 32;
/// Longest name a profile may have, in characters.
pub const MAX_PROFILE_NAME: usize = 40;
/// Largest preferences text read for the saved profiles.
pub const MAX_PREFERENCES_TEXT: usize = 256 * 1024;

/// A saved profile: its name and its points as `[t, left, right]`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedProfile {
    pub name: String,
    pub points: Vec<[f32; 3]>,
}

/// Why a profile cannot be saved; the list it would go into is left as it was.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SavedProfileError {
    #[error("a saved profile needs a name")]
    EmptyName,
    #[error("a saved profile's name is at most {MAX_PROFILE_NAME} characters, not {0}")]
    NameTooLong(usize),
    #[error("there are {MAX_SAVED_PROFILES} saved profiles; forget one first")]
    Full,
    #[error("the stroke has no width profile to save: give it one first")]
    NoProfile,
}

impl SavedProfile {
    /// The profile `profile` saved under `name` (surrounding spaces are dropped).
    pub fn new(name: &str, profile: &WidthProfile) -> Result<SavedProfile, SavedProfileError> {
        let name = clean_name(name)?;
        Ok(SavedProfile {
            name,
            points: profile
                .points()
                .iter()
                .map(|p| [p.t, p.left, p.right])
                .collect(),
        })
    }

    /// The profile this saved one holds, or `None` when its points are not a profile Flare
    /// can draw (too many, a factor out of range, or not finite). Points out of order are put in
    /// order, as a profile from a file always is.
    pub fn profile(&self) -> Option<WidthProfile> {
        let points = self
            .points
            .iter()
            .map(|p| WidthPoint::new(p[0], p[1], p[2]))
            .collect();
        WidthProfile::checked(points).ok().flatten()
    }
}

fn clean_name(name: &str) -> Result<String, SavedProfileError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(SavedProfileError::EmptyName);
    }
    let chars = name.chars().count();
    if chars > MAX_PROFILE_NAME {
        return Err(SavedProfileError::NameTooLong(chars));
    }
    Ok(name.to_owned())
}

/// The list with `entry` in it: replacing a profile of the same name, or added at the end.
/// Refused past [`MAX_SAVED_PROFILES`].
pub fn with_saved(
    list: &[SavedProfile],
    entry: SavedProfile,
) -> Result<Vec<SavedProfile>, SavedProfileError> {
    let mut out = list.to_vec();
    match out.iter().position(|p| p.name == entry.name) {
        Some(i) => out[i] = entry,
        None if out.len() < MAX_SAVED_PROFILES => out.push(entry),
        None => return Err(SavedProfileError::Full),
    }
    Ok(out)
}

/// The list without the profile called `name`; the same list when there is none.
pub fn without_saved(list: &[SavedProfile], name: &str) -> Vec<SavedProfile> {
    list.iter()
        .filter(|p| p.name != name.trim())
        .cloned()
        .collect()
}

/// The saved profile called `name` (surrounding spaces ignored), if there is one.
pub fn find<'a>(list: &'a [SavedProfile], name: &str) -> Option<&'a SavedProfile> {
    let name = name.trim();
    list.iter().find(|p| p.name == name)
}

/// The saved profiles in a preferences text. Other settings are ignored; a text that is not
/// JSON, or has no profiles, has none. Entries past the limit or not usable are left out.
pub fn from_preferences(text: &str) -> Vec<SavedProfile> {
    if text.len() > MAX_PREFERENCES_TEXT {
        return Vec::new();
    }
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(text) else {
        return Vec::new();
    };
    let Some(list) = map.get("width_profiles") else {
        return Vec::new();
    };
    let entries: Vec<SavedProfile> = serde_json::from_value(list.clone()).unwrap_or_default();
    entries
        .into_iter()
        .filter(|p| !p.name.trim().is_empty() && p.profile().is_some())
        .take(MAX_SAVED_PROFILES)
        .collect()
}

/// The preferences text with its saved profiles set to `list`; every other setting is kept as
/// it is. A text that is not a JSON object is replaced by one holding only the profiles.
pub fn preferences_with(text: &str, list: &[SavedProfile]) -> Result<String, serde_json::Error> {
    let mut map = match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(map)) => map,
        _ => serde_json::Map::new(),
    };
    map.insert("width_profiles".to_owned(), serde_json::to_value(list)?);
    serde_json::to_string_pretty(&Value::Object(map))
}
