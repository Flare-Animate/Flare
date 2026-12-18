//! The Library's list as a tree of folders, as Animate shows it: a folder opens and shuts with a
//! click, a symbol dragged onto a folder (or onto a symbol in one) goes in it, and each has a menu
//! to rename it or take it away. While the search box holds text the list is flat, each symbol by
//! its whole path.

use std::collections::HashSet;

use egui::{Sense, Ui};
use flare_document::SymbolKind;
use flare_tools::library::folders;
use flare_ui::{icons, theme};

use super::library::SymbolDrag;
use crate::workspace::{SymbolId, Workspace};

/// How far each level of folders is set in.
pub(crate) const INDENT: f32 = 14.0;

/// One line of the list.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Row {
    Folder {
        path: String,
        depth: usize,
        open: bool,
    },
    Symbol {
        id: SymbolId,
        name: String,
        kind: SymbolKind,
        depth: usize,
    },
}

/// The lines of the list: in each folder its folders first, by name, then its symbols in the
/// library's order; what is in a shut folder is left out.
pub(crate) fn rows(
    entries: &[(SymbolId, String, SymbolKind)],
    all_folders: &[String],
    open: &HashSet<String>,
) -> Vec<Row> {
    let mut out = Vec::new();
    add_rows(&mut out, "", 0, entries, all_folders, open);
    out
}

fn add_rows(
    out: &mut Vec<Row>,
    folder: &str,
    depth: usize,
    entries: &[(SymbolId, String, SymbolKind)],
    all_folders: &[String],
    open: &HashSet<String>,
) {
    let mut inner: Vec<&String> = all_folders
        .iter()
        .filter(|f| folders::folder_of(f) == folder)
        .collect();
    inner.sort_by_key(|f| folders::leaf_of(f).to_lowercase());
    for path in inner {
        let shown = open.contains(path);
        out.push(Row::Folder {
            path: path.clone(),
            depth,
            open: shown,
        });
        if shown {
            add_rows(out, path, depth + 1, entries, all_folders, open);
        }
    }
    for (id, name, kind) in entries {
        if folders::folder_of(name) == folder {
            out.push(Row::Symbol {
                id: *id,
                name: name.clone(),
                kind: *kind,
                depth,
            });
        }
    }
}

/// The words a folder's menu shows, translated once a pass.
pub(crate) struct FolderTexts {
    pub new_folder: String,
    pub rename: String,
    pub delete: String,
}

impl Workspace {
    /// A folder's line: its arrow, icon and name, a drop target for symbols, and its menu.
    pub(crate) fn library_folder_row(
        &mut self,
        ui: &mut Ui,
        path: &str,
        depth: usize,
        open: bool,
        texts: &FolderTexts,
    ) {
        let leaf = folders::leaf_of(path).to_owned();
        if let Some((target, text)) = &mut self.library.renaming_folder
            && target == path
        {
            match name_field(ui, depth as f32 * INDENT + 16.0, text) {
                Naming::Typing => {}
                Naming::Cancelled => self.library.renaming_folder = None,
                Naming::Done => {
                    let text = std::mem::take(text);
                    self.library.renaming_folder = None;
                    self.rename_library_folder(path, &text);
                }
            }
            return;
        }
        let chosen = self.library.selected_folder.as_deref() == Some(path);
        let row = ui.horizontal(|ui| {
            ui.add_space(depth as f32 * INDENT);
            let arrow = if open {
                "chevron-down"
            } else {
                "chevron-right"
            };
            ui.add(icons::image(arrow, 12.0, theme::text_dim()));
            ui.add(icons::image("folder", 16.0, theme::text_dim()));
            ui.selectable_label(chosen, &leaf)
        });
        // The name's own response joins the row's: it is on top, so the clicks on the name land on
        // it, and a response made again with `interact` would not hear them.
        let response = row.response.interact(Sense::click()).union(row.inner);
        if let Some(dropped) = response.dnd_release_payload::<SymbolDrag>() {
            self.move_symbols_to_folder(&[dropped.0], path);
        } else if response.dnd_hover_payload::<SymbolDrag>().is_some() {
            ui.painter().rect_stroke(
                response.rect,
                2.0,
                egui::Stroke::new(1.0, theme::accent()),
                egui::StrokeKind::Inside,
            );
        } else if response.double_clicked() {
            // A double click names it again, as in Animate (its two clicks opened and shut it).
            self.library.renaming_folder = Some((path.to_owned(), leaf.clone()));
        } else if response.clicked() {
            // The folder is what the bar's Rename and Delete act on now.
            self.library.selected_folder = Some(path.to_owned());
            self.library.selected = None;
            if !self.library.open_folders.remove(path) {
                self.library.open_folders.insert(path.to_owned());
            }
        }
        response.context_menu(|ui| {
            if ui.button(&texts.new_folder).clicked() {
                self.library.selected_folder = Some(path.to_owned());
                self.library.selected = None;
                self.new_library_folder();
                ui.close();
            }
            if ui.button(&texts.rename).clicked() {
                self.library.renaming_folder =
                    Some((path.to_owned(), folders::leaf_of(path).into()));
                ui.close();
            }
            if ui.button(&texts.delete).clicked() {
                self.remove_library_folder(path);
                ui.close();
            }
        });
    }
}

/// How naming a folder or a symbol in the list goes this pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Naming {
    Typing,
    Done,
    Cancelled,
}

/// The field a name is typed in, set in by `indent`. It takes the keyboard once, when it first
/// shows, rather than every pass, so a click elsewhere can end the naming; Enter or a click
/// elsewhere keeps the name, Escape keeps the old one.
pub(crate) fn name_field(ui: &mut Ui, indent: f32, text: &mut String) -> Naming {
    let edit = ui
        .horizontal(|ui| {
            ui.add_space(indent);
            ui.add(egui::TextEdit::singleline(text).desired_width(f32::INFINITY))
        })
        .inner;
    let asked = edit.id.with("focus-asked");
    if !ui.data(|d| d.get_temp::<bool>(asked).unwrap_or(false)) {
        edit.request_focus();
        ui.data_mut(|d| d.insert_temp(asked, true));
    }
    let (enter, escape) = ui.input(|i| {
        (
            i.key_pressed(egui::Key::Enter),
            i.key_pressed(egui::Key::Escape),
        )
    });
    let outcome = if escape {
        Naming::Cancelled
    } else if enter || edit.lost_focus() || edit.clicked_elsewhere() {
        Naming::Done
    } else {
        Naming::Typing
    };
    if outcome != Naming::Typing {
        ui.data_mut(|d| d.remove::<bool>(asked));
    }
    outcome
}

/// Where a symbol's line starts, set in by its folder's depth.
pub(crate) fn indent(ui: &mut Ui, depth: usize) {
    if depth > 0 {
        ui.add_space(depth as f32 * INDENT + 12.0);
    }
}

#[cfg(test)]
#[path = "library_tree_tests.rs"]
mod tests;
