//! The width profiles the person saved, kept in the settings file (`preferences.json` in the
//! settings folder) beside their other settings. The rules are `flare_tools::width::saved`; this
//! reads and writes the file, and keeps every other setting in it as it is. The desktop app keeps
//! its own copy while it runs and writes it back at its next change, so a profile saved here
//! shows in the window after it is restarted.

use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use flare_platform::dirs;
use flare_tools::width::saved::{
    MAX_PREFERENCES_TEXT, SavedProfile, from_preferences, preferences_with,
};

fn file() -> Result<PathBuf> {
    dirs::preferences_file().context("there is no settings folder on this computer")
}

/// The saved profiles, or none when there is no settings file yet.
pub fn load() -> Result<Vec<SavedProfile>> {
    let path = file()?;
    match dirs::read_layout(&path, MAX_PREFERENCES_TEXT + 1) {
        Some(text) if text.len() > MAX_PREFERENCES_TEXT => {
            bail!("the settings file is too large to read its saved profiles")
        }
        Some(text) => Ok(from_preferences(&text)),
        None => Ok(Vec::new()),
    }
}

/// Writes `list` as the saved profiles, keeping every other setting in the file.
pub fn store(list: &[SavedProfile]) -> Result<()> {
    let path = file()?;
    let text = match dirs::read_layout(&path, MAX_PREFERENCES_TEXT + 1) {
        Some(text) if text.len() > MAX_PREFERENCES_TEXT => {
            bail!("the settings file is too large to write its saved profiles safely")
        }
        other => other.unwrap_or_default(),
    };
    let written = preferences_with(&text, list).context("the saved profiles cannot be written")?;
    dirs::write_layout(&path, &written)
        .with_context(|| format!("cannot write {}", path.display()))?;
    Ok(())
}
