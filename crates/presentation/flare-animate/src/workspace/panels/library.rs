//! The library panel.

use crate::workspace::{SymbolId, Workspace};
use egui::Ui;
use flare_ui::chrome;
use flare_ui::icons;
use flare_ui::theme;

use super::library_tree::Row;
use super::*;
use flare_tools::library::folders;

/// Height of the preview well above the list: room for a picture and the symbol's name.
const PREVIEW_WELL: f32 = 110.0;

/// The icon that tells the kinds of symbol apart in the list.
/// A symbol being dragged out of the Library, to be let go on the stage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SymbolDrag(pub SymbolId);

pub(crate) fn kind_icon(kind: flare_document::SymbolKind) -> &'static str {
    match kind {
        flare_document::SymbolKind::Graphic => "symbol-graphic",
        flare_document::SymbolKind::MovieClip => "symbol-movie-clip",
        flare_document::SymbolKind::Button => "symbol-button",
    }
}

impl Workspace {
    // ---- library -----------------------------------------------------------------------

    /// A small picture of the symbol's first frame, drawn once per change to the project.
    pub(crate) fn symbol_preview(
        &mut self,
        ctx: &egui::Context,
        symbol: SymbolId,
    ) -> Option<egui::TextureHandle> {
        const BOX: f32 = 96.0;
        let revision = self.session.revision();
        if let Some((id, at, handle)) = &self.library.preview
            && *id == symbol
            && *at == revision
        {
            return Some(handle.clone());
        }
        let handle = self.render_symbol_texture(ctx, symbol, BOX, "library-preview")?;
        self.library.preview = Some((symbol, revision, handle.clone()));
        Some(handle)
    }

    /// The first frame of `symbol` drawn to fit a square of `size` points, as a texture called
    /// `name`. `None` when the symbol is missing or draws nothing.
    pub(crate) fn render_symbol_texture(
        &self,
        ctx: &egui::Context,
        symbol: SymbolId,
        size: f32,
        name: &str,
    ) -> Option<egui::TextureHandle> {
        let boxed = size;
        let document = self.session.document();
        let bounds = flare_tools::ops::symbol_bounds(document, symbol)?;
        let (w, h) = (bounds.width().max(1.0), bounds.height().max(1.0));
        let scale = (boxed / w).min(boxed / h);
        let (pw, ph) = (
            (w * scale).ceil().max(1.0) as u32,
            (h * scale).ceil().max(1.0) as u32,
        );
        let (scratch, scene) = flare_editor::symbol_workspace(document, symbol)?;
        let frame = flare_eval::evaluate_frame(&scratch, scene, 0).ok()?;
        let viewport = flare_render::Viewport {
            x: f64::from(bounds.min.x),
            y: f64::from(bounds.min.y),
            width: f64::from(w),
            height: f64::from(h),
        };
        let image = flare_render::render_viewport(
            &frame,
            &viewport,
            pw,
            ph,
            flare_core::Rgba8::TRANSPARENT,
        )
        .ok()?;
        let picture =
            egui::ColorImage::from_rgba_unmultiplied([pw as usize, ph as usize], image.rgba());
        Some(ctx.load_texture(name, picture, egui::TextureOptions::LINEAR))
    }

    pub(crate) fn library_panel(&mut self, ui: &mut Ui) {
        self.library_sections(ui);
        if self.library.section == crate::workspace::symbols::LibrarySection::Media {
            return self.media_section(ui);
        }
        // Everything in one list: the symbols, then the pictures, videos and sounds.
        let with_media = self.library.section == crate::workspace::symbols::LibrarySection::All;
        let assets = if with_media {
            flare_editor::media::assets(self.document())
        } else {
            Vec::new()
        };
        if self
            .library
            .selected_media
            .is_some_and(|id| !assets.iter().any(|a| a.id == id))
        {
            self.library.selected_media = None;
        }
        let chosen_media = self
            .library
            .selected_media
            .and_then(|id| assets.iter().find(|a| a.id == id))
            .cloned();
        // A video's symbol is listed under Media, with its pictures, not here.
        let entries: Vec<(SymbolId, String, flare_document::SymbolKind)> = self
            .document()
            .symbols()
            .iter()
            .filter(|s| s.video().is_none())
            .map(|s| (s.id(), s.name().to_owned(), s.kind()))
            .collect();
        let ctx = ui.ctx().clone();
        // A preview well above the list, as in other animation tools.
        if let Some(asset) = &chosen_media {
            self.media_well(ui, Some(asset));
            self.replace_image_menu(ui, Some(asset), &assets);
        } else {
            self.symbol_well(ui, &ctx, &entries);
        }
        ui.add_space(4.0);
        self.symbol_list(ui, entries, &assets);
        ui.separator();
        self.library_bar(ui, chosen_media.map(|a| a.id));
    }

    /// The picture of the chosen symbol, with its name.
    fn symbol_well(
        &mut self,
        ui: &mut Ui,
        ctx: &egui::Context,
        entries: &[(SymbolId, String, flare_document::SymbolKind)],
    ) {
        let well = egui::Frame::new()
            .fill(theme::field())
            .stroke(egui::Stroke::new(1.0, theme::border()))
            .corner_radius(4.0);
        let shown = well.show(ui, |ui| {
            ui.set_width(ui.available_width());
            let preview = self
                .library
                .selected
                .and_then(|id| self.symbol_preview(ctx, id));
            // The same height with or without a picture, with what there is centered in it.
            chrome::centered_block(ui, PREVIEW_WELL, |ui| {
                match &preview {
                    Some(texture) => {
                        ui.add(egui::Image::new(texture).max_size(egui::vec2(80.0, 80.0)));
                    }
                    None => {
                        ui.add(icons::image("symbol-graphic", 28.0, theme::text_disabled()));
                    }
                }
                ui.weak(
                    match self.library.selected.and_then(|id| {
                        entries
                            .iter()
                            .find(|(s, _, _)| *s == id)
                            .map(|(_, n, _)| folders::leaf_of(n).to_owned())
                    }) {
                        Some(name) => name,
                        None => tr!(self, "lib-none-selected"),
                    },
                );
            });
        });
        // The picture is a handle too: dragged onto the stage, it places the symbol there.
        let handle = shown.response.interact(egui::Sense::drag());
        if handle.drag_started()
            && let Some(id) = self.library.selected
        {
            egui::DragAndDrop::set_payload(ui.ctx(), SymbolDrag(id));
        }
    }

    /// The kind of new symbols, the search and the list: the symbols, then `assets`.
    fn symbol_list(
        &mut self,
        ui: &mut Ui,
        entries: Vec<(SymbolId, String, flare_document::SymbolKind)>,
        assets: &[flare_editor::media::Asset],
    ) {
        let new_symbols = tr!(self, "lib-new-symbols");
        let kind_names = flare_document::SymbolKind::ALL.map(|kind| (kind, self.kind_label(kind)));
        let kind_name = |kind: flare_document::SymbolKind| {
            kind_names
                .iter()
                .find(|(k, _)| *k == kind)
                .map_or_else(String::new, |(_, name)| name.clone())
        };
        chrome::row(ui, &new_symbols, |ui| {
            egui::ComboBox::from_id_salt("new_symbol_kind")
                .selected_text(kind_name(self.library.new_kind))
                .show_ui(ui, |ui| {
                    for kind in flare_document::SymbolKind::ALL {
                        ui.selectable_value(&mut self.library.new_kind, kind, kind_name(kind));
                    }
                });
        });
        let search_hint = tr!(self, "lib-search");
        ui.add(
            egui::TextEdit::singleline(&mut self.library.search)
                .hint_text(search_hint)
                .desired_width(f32::INFINITY),
        );
        let needle = self.library.search.trim().to_lowercase();
        let entries: Vec<(SymbolId, String, flare_document::SymbolKind)> = entries
            .into_iter()
            .filter(|(_, name, _)| needle.is_empty() || name.to_lowercase().contains(&needle))
            .collect();
        let assets: Vec<flare_editor::media::Asset> = assets
            .iter()
            .filter(|a| needle.is_empty() || a.name.to_lowercase().contains(&needle))
            .cloned()
            .collect();
        ui.add_space(4.0);
        let (empty, empty_hint) = (tr!(self, "lib-empty"), tr!(self, "lib-empty-hint"));
        let (rename, type_label, delete) = (
            tr!(self, "lib-rename"),
            tr!(self, "lib-type"),
            tr!(self, "lib-delete"),
        );
        let folder_texts = super::library_tree::FolderTexts {
            new_folder: tr!(self, "lib-new-folder"),
            rename: tr!(self, "lib-rename-folder"),
            delete: tr!(self, "lib-delete-folder"),
        };
        let to_top = tr!(self, "lib-move-to-top");
        let nothing = entries.is_empty() && assets.is_empty();
        // Searching lists every match by its whole path; otherwise the folders are a tree.
        let searching = !needle.is_empty();
        let rows: Vec<Row> = if searching {
            entries
                .into_iter()
                .map(|(id, name, kind)| Row::Symbol {
                    id,
                    name,
                    kind,
                    depth: 0,
                })
                .collect()
        } else {
            let all_folders = self.library_folders();
            super::library_tree::rows(&entries, &all_folders, &self.library.open_folders)
        };
        let list_height = (ui.available_height() - 34.0).max(40.0);
        egui::ScrollArea::vertical()
            .max_height(list_height)
            .auto_shrink(false)
            .show(ui, |ui| {
                if nothing {
                    chrome::empty_state(ui, "panel-library", &empty);
                    ui.vertical_centered(|ui| {
                        ui.weak(&empty_hint);
                    });
                }
                for row in rows {
                    let (id, name, kind, depth) = match row {
                        Row::Folder { path, depth, open } => {
                            self.library_folder_row(ui, &path, depth, open, &folder_texts);
                            continue;
                        }
                        Row::Symbol {
                            id,
                            name,
                            kind,
                            depth,
                        } => (id, name, kind, depth),
                    };
                    let folder = folders::folder_of(&name).to_owned();
                    let shown = if searching {
                        name.clone()
                    } else {
                        folders::leaf_of(&name).to_owned()
                    };
                    let chosen = self.library.selected == Some(id);
                    if let Some((target, text)) = &mut self.library.renaming
                        && *target == id
                    {
                        // Only its own name is typed; it stays in its folder.
                        let indent = if depth > 0 {
                            depth as f32 * super::library_tree::INDENT + 12.0
                        } else {
                            0.0
                        };
                        match super::library_tree::name_field(ui, indent, text) {
                            super::library_tree::Naming::Typing => {}
                            super::library_tree::Naming::Cancelled => self.library.renaming = None,
                            super::library_tree::Naming::Done => {
                                let text = std::mem::take(text);
                                self.library.renaming = None;
                                let leaf = text.trim().replace(folders::FOLDER_SEPARATOR, " ");
                                self.rename_symbol(id, &folders::joined(&folder, leaf.trim()));
                            }
                        }
                        continue;
                    }
                    let response = ui
                        .horizontal(|ui| {
                            super::library_tree::indent(ui, depth);
                            ui.add(icons::image(kind_icon(kind), 16.0, theme::text_dim()))
                                .on_hover_text(kind_name(kind));
                            ui.selectable_label(chosen, shown)
                        })
                        .inner
                        .interact(egui::Sense::drag());
                    // Another symbol let go on this one goes into its folder.
                    if let Some(dropped) = response.dnd_release_payload::<SymbolDrag>()
                        && dropped.0 != id
                    {
                        self.move_symbols_to_folder(&[dropped.0], &folder);
                    }
                    // Dragged onto the stage, an instance of it goes where it is let go.
                    if response.drag_started() {
                        self.library.selected = Some(id);
                        self.library.selected_media = None;
                        egui::DragAndDrop::set_payload(ui.ctx(), SymbolDrag(id));
                    }
                    response.context_menu(|ui| {
                        if ui.button(&rename).clicked() {
                            self.library.renaming = Some((id, folders::leaf_of(&name).to_owned()));
                            ui.close();
                        }
                        ui.menu_button(&type_label, |ui| {
                            for option in flare_document::SymbolKind::ALL {
                                if ui
                                    .selectable_label(kind == option, kind_name(option))
                                    .clicked()
                                {
                                    self.set_symbol_kind(id, option);
                                    ui.close();
                                }
                            }
                        });
                        if !folder.is_empty() && ui.button(&to_top).clicked() {
                            self.move_symbols_to_folder(&[id], "");
                            ui.close();
                        }
                        if ui.button(&delete).clicked() {
                            self.delete_symbol(id);
                            ui.close();
                        }
                    });
                    if response.clicked() {
                        self.library.selected = Some(id);
                        self.library.selected_media = None;
                        self.library.selected_folder = None;
                    }
                    if response.double_clicked() {
                        self.library.selected = Some(id);
                        self.library.selected_media = None;
                        self.place_selected_symbol();
                    }
                }
                if !assets.is_empty() {
                    ui.add_space(4.0);
                    self.media_groups(ui, &assets);
                }
            });
    }

    /// Place, new symbol, rename and delete under the list; with an asset chosen, the asset's
    /// own bar.
    fn library_bar(&mut self, ui: &mut Ui, chosen_media: Option<flare_editor::media::AssetId>) {
        if chosen_media.is_some() {
            return self.media_bar(ui);
        }
        let kind_name = |ws: &Self, kind| ws.kind_label(kind);
        let place = tr!(self, "lib-place");
        let new_symbol = tr!(
            self,
            "lib-new-symbol",
            &[("kind", kind_name(self, self.library.new_kind).as_str())],
        );
        let (new_folder, rename_symbol, delete_symbol) = (
            tr!(self, "lib-new-folder"),
            tr!(self, "lib-rename-symbol"),
            tr!(self, "lib-delete-symbol"),
        );
        ui.horizontal(|ui| {
            if chrome::icon_button(
                ui,
                "plus",
                BAR_ICON,
                false,
                self.library.selected.is_some(),
                &place,
            )
            .clicked()
            {
                self.place_selected_symbol();
            }
            let editable = !self.in_symbol();
            if chrome::icon_button(
                ui,
                kind_icon(self.library.new_kind),
                BAR_ICON,
                false,
                editable,
                &new_symbol,
            )
            .clicked()
            {
                self.open_new_symbol_dialog();
            }
            if self.library.section == crate::workspace::symbols::LibrarySection::All {
                let import = tr!(self, "media-import");
                if chrome::icon_button(ui, "file-import", BAR_ICON, false, editable, &import)
                    .clicked()
                {
                    self.dialog = Some(crate::workspace::DialogRequest::ImportToLibrary);
                }
            }
            if chrome::icon_button(ui, "folder", BAR_ICON, false, editable, &new_folder).clicked() {
                self.new_library_folder();
            }
            let selected = self.library.selected.filter(|_| editable);
            // With a folder clicked last and no symbol chosen, Rename and Delete are the folder's.
            let folder = self
                .library
                .selected_folder
                .clone()
                .filter(|_| editable && selected.is_none());
            if chrome::icon_button(
                ui,
                "settings",
                BAR_ICON,
                false,
                selected.is_some() || folder.is_some(),
                &rename_symbol,
            )
            .clicked()
            {
                if let Some(id) = selected
                    && let Some(symbol) = self.document().symbol(id)
                {
                    self.library.renaming = Some((id, folders::leaf_of(symbol.name()).to_owned()));
                } else if let Some(path) = folder.clone() {
                    let leaf = folders::leaf_of(&path).to_owned();
                    self.library.renaming_folder = Some((path, leaf));
                }
            }
            if chrome::icon_button(
                ui,
                "delete",
                BAR_ICON,
                false,
                selected.is_some() || folder.is_some(),
                &delete_symbol,
            )
            .clicked()
            {
                if let Some(id) = selected {
                    self.delete_symbol(id);
                } else if let Some(path) = folder {
                    self.remove_library_folder(&path);
                }
            }
        });
    }
}
