//! The Library's folders on the workspace's side: making one, putting symbols in it, renaming and
//! taking it away (`flare_tools::library::folders` says what each rename is). A folder lives in
//! the names of the symbols in it, as in Animate; one made here and still empty is kept until the
//! document is closed.

use flare_tools::library::folders;

use super::*;

impl Workspace {
    /// The folder a new folder goes in: the one clicked last, or the chosen symbol's.
    fn folder_here(&self) -> String {
        self.library.selected_folder.clone().unwrap_or_else(|| {
            self.library
                .selected
                .and_then(|id| self.document().symbol(id))
                .map_or_else(String::new, |s| folders::folder_of(s.name()).to_owned())
        })
    }

    /// Every folder the library shows: those in the symbols' names and those made here.
    pub(super) fn library_folders(&self) -> Vec<String> {
        let names = self.document().symbols().iter().map(|s| s.name());
        let made = self.library.made_folders.iter().map(|f| {
            // A made folder counts as holding something, so it and its parents are listed.
            format!("{f}{}x", folders::FOLDER_SEPARATOR)
        });
        let made: Vec<String> = made.collect();
        folders::folders_of(names.chain(made.iter().map(String::as_str)))
    }

    /// New Folder: an untitled folder where the library was last clicked, open for its name.
    pub fn new_library_folder(&mut self) {
        let parent = self.folder_here();
        let taken = self.library_folders();
        let path = (1..=999)
            .map(|n| {
                let leaf = tr!(self, "lib-folder-untitled", &[("n", &n.to_string())]);
                folders::joined(&parent, &leaf)
            })
            .find(|path| !taken.contains(path));
        let Some(path) = path else { return };
        if !parent.is_empty() {
            self.library.open_folders.insert(parent);
        }
        self.library.made_folders.push(path.clone());
        self.library.selected_folder = Some(path.clone());
        let leaf = folders::leaf_of(&path).to_owned();
        self.library.renaming_folder = Some((path, leaf));
    }

    /// Puts `symbols` in `folder` (`""` for the top of the library), as one undo step.
    pub fn move_symbols_to_folder(&mut self, symbols: &[SymbolId], folder: &str) {
        if self.in_symbol() {
            return self.report(tr!(self, "lib-leave-editing"));
        }
        match folders::move_to_folder(self.document(), symbols, folder) {
            Ok(commands) if commands.is_empty() => {}
            Ok(commands) => {
                self.run_batch(commands, "move to a folder");
                if !folder.is_empty() {
                    self.library.open_folders.insert(folder.to_owned());
                }
            }
            Err(error) => self.report_folder_refusal(error),
        }
    }

    /// Renames the folder at `path` to `leaf`, keeping it where it is, with what is in it.
    pub fn rename_library_folder(&mut self, path: &str, leaf: &str) {
        let leaf = leaf.trim().replace(folders::FOLDER_SEPARATOR, " ");
        if leaf.trim().is_empty() || self.in_symbol() {
            return;
        }
        let to = folders::joined(folders::folder_of(path), leaf.trim());
        if to == path {
            return;
        }
        match folders::rename_folder(self.document(), path, &to) {
            Ok(commands) => {
                if !commands.is_empty() {
                    self.run_batch(commands, "rename the folder");
                }
                let moved = |f: &String| {
                    folders::is_within(f, path).then(|| format!("{to}{}", &f[path.len()..]))
                };
                for list in [&mut self.library.made_folders] {
                    for f in list.iter_mut() {
                        if let Some(new) = moved(f) {
                            *f = new;
                        }
                    }
                }
                let open: Vec<String> = self.library.open_folders.drain().collect();
                self.library.open_folders =
                    open.into_iter().map(|f| moved(&f).unwrap_or(f)).collect();
                self.library.selected_folder = Some(to);
            }
            Err(error) => self.report_folder_refusal(error),
        }
    }

    /// Takes the folder at `path` away; what was in it goes up into the folder it was in.
    pub fn remove_library_folder(&mut self, path: &str) {
        if self.in_symbol() {
            return self.report(tr!(self, "lib-leave-editing"));
        }
        match folders::remove_folder(self.document(), path) {
            Ok(commands) => {
                if !commands.is_empty() {
                    self.run_batch(commands, "delete the folder");
                }
                let parent = folders::folder_of(path).to_owned();
                for f in &mut self.library.made_folders {
                    if let Some(rest) = f
                        .strip_prefix(path)
                        .and_then(|r| r.strip_prefix(folders::FOLDER_SEPARATOR))
                    {
                        *f = folders::joined(&parent, rest);
                    }
                }
                self.library.made_folders.retain(|f| f != path);
                self.library.selected_folder = None;
            }
            Err(error) => self.report_folder_refusal(error),
        }
    }

    fn report_folder_refusal(&mut self, error: flare_tools::library::SymbolError) {
        let text = match error {
            flare_tools::library::SymbolError::NameTaken => tr!(self, "lib-folder-name-taken"),
            other => other.to_string(),
        };
        self.report(text);
    }
}
