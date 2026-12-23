//! Library folders, as Animate keeps them: a symbol's name is its path, the folders it is in and
//! its own name joined by `/` ("MICOTUCO/_partes/HEAD"), so a library brought from an Animate
//! document keeps its folders and a symbol moves between folders by its name alone. Each function
//! returns the renames to run as one undo step, or why it would do nothing.

use flare_commands::Command;
use flare_core::SymbolId;
use flare_document::Document;

use super::{MAX_SYMBOL_NAME_CHARS, SymbolError};

/// What parts a symbol's path: folders, then the symbol's own name.
pub const FOLDER_SEPARATOR: char = '/';

/// The folder `name` is in: everything before its last separator, `""` at the top.
pub fn folder_of(name: &str) -> &str {
    name.rsplit_once(FOLDER_SEPARATOR)
        .map_or("", |(folder, _)| folder)
}

/// The last part of `name`, what the library lists it as.
pub fn leaf_of(name: &str) -> &str {
    name.rsplit_once(FOLDER_SEPARATOR)
        .map_or(name, |(_, leaf)| leaf)
}

/// `leaf` in `folder` (`""` for the top).
pub fn joined(folder: &str, leaf: &str) -> String {
    if folder.is_empty() {
        leaf.to_owned()
    } else {
        format!("{folder}{FOLDER_SEPARATOR}{leaf}")
    }
}

/// Every folder the library's names make, each parent before what is in it ("A", "A/B").
pub fn folders_of<'a>(names: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut out = std::collections::BTreeSet::new();
    for name in names {
        let mut folder = folder_of(name);
        while !folder.is_empty() {
            if !out.insert(folder.to_owned()) {
                break;
            }
            folder = folder_of(folder);
        }
    }
    out.into_iter().collect()
}

/// Whether `name` is `folder` itself or anything inside it.
pub fn is_within(name: &str, folder: &str) -> bool {
    name == folder
        || name
            .strip_prefix(folder)
            .is_some_and(|rest| rest.starts_with(FOLDER_SEPARATOR))
}

/// Puts `symbols` in `folder` (`""` for the top), each keeping its own name. Refused when a name
/// would be taken twice or grow too long; a symbol already there is left alone.
pub fn move_to_folder(
    document: &Document,
    symbols: &[SymbolId],
    folder: &str,
) -> Result<Vec<Command>, SymbolError> {
    let folder = folder.trim_matches(FOLDER_SEPARATOR);
    renames(document, |id, name| {
        if !symbols.contains(&id) {
            return None;
        }
        Some(joined(folder, leaf_of(name)))
    })
}

/// Renames the folder `from` to `to` (a whole path), with everything inside it.
pub fn rename_folder(
    document: &Document,
    from: &str,
    to: &str,
) -> Result<Vec<Command>, SymbolError> {
    let to = to.trim().trim_matches(FOLDER_SEPARATOR);
    if to.is_empty() {
        return Err(SymbolError::NameEmpty);
    }
    renames(document, |_, name| {
        is_within(name, from).then(|| format!("{to}{}", &name[from.len()..]))
    })
}

/// Takes the folder `folder` away, its symbols and folders going up into the folder it was in.
pub fn remove_folder(document: &Document, folder: &str) -> Result<Vec<Command>, SymbolError> {
    let parent = folder_of(folder);
    renames(document, |_, name| {
        let rest = name.strip_prefix(folder)?.strip_prefix(FOLDER_SEPARATOR)?;
        Some(joined(parent, rest))
    })
}

/// The renames `rename` asks for (`None` leaves a symbol as it is), checked together: no two
/// symbols may end up with one name, and none may be empty or too long.
fn renames(
    document: &Document,
    rename: impl Fn(SymbolId, &str) -> Option<String>,
) -> Result<Vec<Command>, SymbolError> {
    let mut names: Vec<(SymbolId, String, bool)> = document
        .symbols()
        .iter()
        .map(|symbol| match rename(symbol.id(), symbol.name()) {
            Some(new) if new != symbol.name() => (symbol.id(), new, true),
            _ => (symbol.id(), symbol.name().to_owned(), false),
        })
        .collect();
    if names
        .iter()
        .any(|(_, name, changed)| *changed && leaf_of(name).trim().is_empty())
    {
        return Err(SymbolError::NameEmpty);
    }
    if names
        .iter()
        .any(|(_, name, changed)| *changed && name.chars().count() > MAX_SYMBOL_NAME_CHARS)
    {
        return Err(SymbolError::NameTooLong);
    }
    let mut counts = std::collections::HashMap::new();
    for (_, name, _) in &names {
        *counts.entry(name.clone()).or_insert(0_usize) += 1;
    }
    if names
        .iter()
        .any(|(_, name, changed)| *changed && counts.get(name).copied().unwrap_or(0) > 1)
    {
        return Err(SymbolError::NameTaken);
    }
    names.retain(|(_, _, changed)| *changed);
    Ok(names
        .into_iter()
        .map(|(symbol, name, _)| Command::RenameSymbol { symbol, name })
        .collect())
}

#[cfg(test)]
#[path = "folders_tests.rs"]
mod tests;
