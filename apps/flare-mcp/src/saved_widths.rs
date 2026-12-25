//! The width profiles the person saved, kept in the settings file beside their other settings: the
//! rules are `flare_tools::width::saved`, and this reads and writes the file, keeping every other
//! setting in it. The desktop app keeps its own copy while it runs, so a profile saved here shows
//! in the window after the app is restarted. Its twin in `flare-cli` reads the same file.

use std::path::{Path, PathBuf};

use flare_platform::dirs;
use flare_tools::width::saved::{
    MAX_PREFERENCES_TEXT, SavedProfile, from_preferences, preferences_with,
};

/// The settings file: `over` when a caller named one, else the person's own.
fn file(over: Option<&Path>) -> Result<PathBuf, String> {
    match over {
        Some(path) => Ok(path.to_owned()),
        None => dirs::preferences_file()
            .ok_or_else(|| "there is no settings folder on this computer".to_owned()),
    }
}

/// The saved profiles, or none when there is no settings file yet.
pub fn load(over: Option<&Path>) -> Result<Vec<SavedProfile>, String> {
    match dirs::read_layout(&file(over)?, MAX_PREFERENCES_TEXT + 1) {
        Some(text) if text.len() > MAX_PREFERENCES_TEXT => {
            Err("the settings file is too large to read its saved profiles".to_owned())
        }
        Some(text) => Ok(from_preferences(&text)),
        None => Ok(Vec::new()),
    }
}

/// Writes `list` as the saved profiles, keeping every other setting in the file.
pub fn store(over: Option<&Path>, list: &[SavedProfile]) -> Result<(), String> {
    let path = file(over)?;
    let text = match dirs::read_layout(&path, MAX_PREFERENCES_TEXT + 1) {
        Some(text) if text.len() > MAX_PREFERENCES_TEXT => {
            return Err(
                "the settings file is too large to write its saved profiles safely".to_owned(),
            );
        }
        other => other.unwrap_or_default(),
    };
    let written = preferences_with(&text, list)
        .map_err(|e| format!("the saved profiles cannot be written: {e}"))?;
    dirs::write_layout(&path, &written).map_err(|e| format!("cannot write {}: {e}", path.display()))
}
