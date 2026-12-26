//! The Library's Media section: the pictures and videos brought into the document, each with a
//! preview, its size and length, and a drag onto the timeline that places it as a clip. What is
//! listed and placed is `flare_editor::media`'s.

use egui::{Color32, Sense, Ui};
use flare_editor::media::{self, Asset, AssetId, Track};
use flare_ui::{chrome, icons, theme};

use super::BAR_ICON;
use crate::workspace::symbols::LibrarySection;
use crate::workspace::{DialogRequest, Workspace};

/// The longest side of a preview, in pixels.
const PREVIEW_SIDE: u32 = 96;
/// Height of the preview well above the list.
const PREVIEW_WELL: f32 = 110.0;

/// What a drag out of the Media section carries: the asset to place where it is let go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MediaDrag(pub AssetId);

/// The icon of a kind of asset.
pub(crate) fn asset_icon(id: AssetId) -> &'static str {
    match id {
        AssetId::Image(_) => "bitmap",
        AssetId::Video(_) => "film",
        AssetId::Sound(_) => "waveform",
    }
}

/// `rgba`, `w` by `h`, sampled down to at most [`PREVIEW_SIDE`] on its longest side.
fn shrunk(rgba: &[u8], w: u32, h: u32) -> egui::ColorImage {
    let k = (f64::from(PREVIEW_SIDE) / f64::from(w.max(h).max(1))).min(1.0);
    let (pw, ph) = (
        ((f64::from(w) * k).round() as u32).max(1),
        ((f64::from(h) * k).round() as u32).max(1),
    );
    let mut out = Vec::with_capacity((pw * ph * 4) as usize);
    for y in 0..ph {
        let sy = (u64::from(y) * u64::from(h) / u64::from(ph)) as usize;
        for x in 0..pw {
            let sx = (u64::from(x) * u64::from(w) / u64::from(pw)) as usize;
            let at = (sy * w as usize + sx) * 4;
            out.extend_from_slice(rgba.get(at..at + 4).unwrap_or(&[0, 0, 0, 0]));
        }
    }
    egui::ColorImage::from_rgba_unmultiplied([pw as usize, ph as usize], &out)
}

impl Workspace {
    /// The Library's filter: everything in one list, only the symbols, or only the imported
    /// pictures, videos and sounds.
    pub(crate) fn library_sections(&mut self, ui: &mut Ui) {
        let count = media::assets(self.document()).len();
        let all = tr!(self, "lib-section-all");
        let symbols = tr!(self, "lib-section-symbols");
        let media_label = tr_n!(self, "lib-section-media", count);
        ui.horizontal(|ui| {
            let section = &mut self.library.section;
            ui.selectable_value(section, LibrarySection::All, all);
            ui.selectable_value(section, LibrarySection::Symbols, symbols);
            ui.selectable_value(section, LibrarySection::Media, media_label);
        });
        ui.add_space(2.0);
    }

    /// A small picture of the asset's first picture, made once per asset.
    fn media_preview(&mut self, ctx: &egui::Context, id: AssetId) -> Option<egui::TextureHandle> {
        let document = self.document();
        let bitmap = match id {
            AssetId::Image(bitmap) => document.bitmap(bitmap),
            AssetId::Video(symbol) => document
                .symbol(symbol)
                .and_then(|s| media::first_picture(document, s)),
            AssetId::Sound(_) => None,
        }?;
        let hash = *bitmap.content_hash();
        if let Some((at, previous, handle)) = &self.library.media_preview
            && *at == id
            && *previous == hash
        {
            return Some(handle.clone());
        }
        let picture = shrunk(bitmap.pixels(), bitmap.width(), bitmap.height());
        let handle = ctx.load_texture("media-preview", picture, egui::TextureOptions::LINEAR);
        self.library.media_preview = Some((id, hash, handle.clone()));
        Some(handle)
    }

    /// One line about an asset: its kind, size and length.
    fn asset_about(&self, asset: &Asset) -> String {
        let (w, h) = (asset.size.0.to_string(), asset.size.1.to_string());
        match asset.id {
            AssetId::Sound(_) => {
                let seconds = format!("{:.1}", asset.sound_seconds.unwrap_or(0.0));
                tr!(self, "media-about-audio", &[("seconds", seconds.as_str())])
            }
            AssetId::Image(_) => tr!(
                self,
                "media-about-image",
                &[("width", w.as_str()), ("height", h.as_str())]
            ),
            AssetId::Video(_) => {
                let about = tr_n!(
                    self,
                    "media-about-video",
                    asset.frames,
                    &[("width", w.as_str()), ("height", h.as_str())]
                );
                match asset.sound_seconds {
                    Some(seconds) => {
                        let seconds = format!("{seconds:.1}");
                        let sound =
                            tr!(self, "media-about-sound", &[("seconds", seconds.as_str())]);
                        format!("{about}, {sound}")
                    }
                    None => about,
                }
            }
        }
    }

    pub(crate) fn media_section(&mut self, ui: &mut Ui) {
        let all = media::assets(self.document());
        if self
            .library
            .selected_media
            .is_some_and(|id| !all.iter().any(|a| a.id == id))
        {
            self.library.selected_media = None;
        }
        let chosen = self
            .library
            .selected_media
            .and_then(|id| all.iter().find(|a| a.id == id))
            .cloned();
        self.media_well(ui, chosen.as_ref());
        self.replace_image_menu(ui, chosen.as_ref(), &all);
        ui.add_space(4.0);
        let search_hint = tr!(self, "lib-search");
        ui.add(
            egui::TextEdit::singleline(&mut self.library.search)
                .hint_text(search_hint)
                .desired_width(f32::INFINITY),
        );
        let needle = self.library.search.trim().to_lowercase();
        let shown: Vec<Asset> = all
            .into_iter()
            .filter(|a| needle.is_empty() || a.name.to_lowercase().contains(&needle))
            .collect();
        ui.add_space(4.0);
        // Room for the separator and the bar only: the hint goes inside the list, as a line that
        // wraps in a narrow panel would push the bar out of it.
        let list_height = (ui.available_height() - 40.0).max(40.0);
        let (empty, empty_hint) = (tr!(self, "media-empty"), tr!(self, "media-empty-hint"));
        egui::ScrollArea::vertical()
            .id_salt("media_list")
            .max_height(list_height)
            .auto_shrink(false)
            .show(ui, |ui| {
                if shown.is_empty() {
                    chrome::empty_state(ui, "film", &empty);
                    ui.vertical_centered(|ui| ui.weak(&empty_hint));
                }
                self.media_groups(ui, &shown);
            });
        ui.separator();
        self.media_bar(ui);
    }

    /// The preview of the chosen asset, with its name and what it is.
    pub(crate) fn media_well(&mut self, ui: &mut Ui, chosen: Option<&Asset>) {
        let ctx = ui.ctx().clone();
        let preview = chosen.and_then(|a| self.media_preview(&ctx, a.id));
        let caption = match chosen {
            Some(asset) => format!("{}\n{}", asset.name, self.asset_about(asset)),
            None => tr!(self, "media-none-selected"),
        };
        let shown = egui::Frame::new()
            .fill(theme::field())
            .stroke(egui::Stroke::new(1.0, theme::border()))
            .corner_radius(4.0)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                chrome::centered_block(ui, PREVIEW_WELL, |ui| {
                    match &preview {
                        Some(texture) => {
                            ui.add(egui::Image::new(texture).max_size(egui::vec2(80.0, 64.0)));
                        }
                        None => {
                            let icon = chosen.as_ref().map_or("film", |a| asset_icon(a.id));
                            ui.add(icons::image(icon, 28.0, theme::text_disabled()));
                        }
                    }
                    ui.vertical_centered(|ui| ui.weak(&caption));
                });
            });
        // The picture is a handle too: dragged onto the stage or the timeline, it places there.
        let handle = shown.response.interact(egui::Sense::drag());
        if handle.drag_started()
            && let Some(asset) = chosen
        {
            egui::DragAndDrop::set_payload(ui.ctx(), MediaDrag(asset.id));
        }
    }

    /// Takes another picture of the same size in place of the chosen one, wherever it is shown.
    pub(crate) fn replace_image_menu(
        &mut self,
        ui: &mut Ui,
        chosen: Option<&Asset>,
        all: &[Asset],
    ) {
        let Some(dest) = chosen.filter(|a| matches!(a.id, AssetId::Image(_))) else {
            return;
        };
        let fits = |a: &&Asset| {
            matches!(a.id, AssetId::Image(_)) && a.id != dest.id && a.size == dest.size
        };
        if self.in_symbol() || !all.iter().any(|a| fits(&a)) {
            return;
        }
        ui.add_space(4.0);
        let label = tr!(self, "media-replace");
        ui.menu_button(&label, |ui| {
            egui::ScrollArea::vertical()
                .max_height(240.0)
                .show(ui, |ui| {
                    for src in all.iter().filter(fits) {
                        let button = ui
                            .push_id(src.id, |ui| {
                                ui.button(&src.name).on_hover_text(src.id.uuid())
                            })
                            .inner;
                        if button.clicked() {
                            self.replace_library_image(dest.id, src.id);
                            ui.close();
                        }
                    }
                });
        });
    }

    /// The assets, under a heading for each kind, with the hint about dragging them.
    pub(crate) fn media_groups(&mut self, ui: &mut Ui, shown: &[Asset]) {
        let groups = [
            (tr!(self, "media-videos"), "video"),
            (tr!(self, "media-images"), "image"),
            (tr!(self, "media-audio"), "audio"),
        ];
        for (heading, kind) in &groups {
            let group: Vec<&Asset> = shown.iter().filter(|a| a.id.kind_name() == *kind).collect();
            if group.is_empty() {
                continue;
            }
            ui.label(egui::RichText::new(heading.as_str()).small().weak());
            for asset in group {
                self.media_row(ui, asset);
            }
        }
        if !shown.is_empty() {
            ui.add_space(6.0);
            let drag_hint = tr!(self, "media-drag-hint");
            ui.label(egui::RichText::new(drag_hint.as_str()).small().weak());
        }
    }

    /// One asset in the list: chosen by a click, placed at the playhead by a double click, and
    /// dragged onto the timeline.
    fn media_row(&mut self, ui: &mut Ui, asset: &Asset) {
        let chosen = self.library.selected_media == Some(asset.id);
        let response = ui
            .horizontal(|ui| {
                ui.add(icons::image(asset_icon(asset.id), 16.0, theme::text_dim()));
                ui.selectable_label(chosen, asset.name.clone())
            })
            .inner
            .interact(Sense::drag())
            .on_hover_text(self.asset_about(asset));
        if response.drag_started() || response.clicked() {
            self.library.selected = None;
        }
        if response.drag_started() {
            self.library.selected_media = Some(asset.id);
            egui::DragAndDrop::set_payload(ui.ctx(), MediaDrag(asset.id));
        }
        if response.clicked() {
            self.library.selected_media = Some(asset.id);
        }
        if response.double_clicked() {
            self.place_media(asset.id, self.media_track(), self.frame);
        }
        let (here, new_layer, delete) = (
            tr!(self, "media-place-here"),
            tr!(self, "media-place-new-layer"),
            tr!(self, "media-delete"),
        );
        response.context_menu(|ui| {
            if ui.button(&here).clicked() {
                self.place_media(asset.id, self.media_track(), self.frame);
                ui.close();
            }
            if ui.button(&new_layer).clicked() {
                self.place_media(asset.id, Track::NewLayer, self.frame);
                ui.close();
            }
            if ui.button(&delete).clicked() {
                self.delete_media(asset.id);
                ui.close();
            }
        });
    }

    /// Import, place and delete, under the list.
    pub(crate) fn media_bar(&mut self, ui: &mut Ui) {
        let (import, place, delete) = (
            tr!(self, "media-import"),
            tr!(self, "media-place-here"),
            tr!(self, "media-delete"),
        );
        let editable = !self.in_symbol();
        let chosen = self.library.selected_media.filter(|_| editable);
        ui.horizontal(|ui| {
            if chrome::icon_button(ui, "file-import", BAR_ICON, false, editable, &import).clicked()
            {
                self.dialog = Some(DialogRequest::ImportToLibrary);
            }
            if chrome::icon_button(ui, "plus", BAR_ICON, false, chosen.is_some(), &place).clicked()
                && let Some(id) = chosen
            {
                self.place_media(id, self.media_track(), self.frame);
            }
            if chrome::icon_button(ui, "delete", BAR_ICON, false, chosen.is_some(), &delete)
                .clicked()
                && let Some(id) = chosen
            {
                self.delete_media(id);
            }
        });
    }

    pub(crate) fn replace_library_image(&mut self, target: AssetId, source: AssetId) {
        if self.in_symbol() {
            return;
        }
        match media::replace_image(self.document(), target, source) {
            Ok(commands) => self.run_batch(commands, &tr!(self, "media-replace")),
            Err(e) => self.report(e.to_string()),
        }
    }

    /// Takes `id` out of the Library, unless the timeline still shows it.
    pub fn delete_media(&mut self, id: AssetId) {
        if self.in_symbol() {
            self.report(tr!(self, "lib-leave-editing"));
            return;
        }
        match media::remove(self.session.document(), id) {
            Ok(commands) => {
                let label = tr!(self, "media-delete-step");
                if let Err(error) = self.session.apply_labeled(commands, &label) {
                    let text = tr!(
                        self,
                        "media-cannot-delete",
                        &[("error", &error.to_string())]
                    );
                    self.report(text);
                    return;
                }
                if self.library.selected_media == Some(id) {
                    self.library.selected_media = None;
                }
                self.library.media_preview = None;
            }
            Err(error) => {
                let text = tr!(
                    self,
                    "media-cannot-delete",
                    &[("error", &error.to_string())]
                );
                self.report(text);
            }
        }
    }

    /// The name of what is being dragged out of the Library (a picture, video or sound, or a
    /// symbol), drawn beside the pointer.
    pub(crate) fn paint_media_drag(&self, ctx: &egui::Context) {
        let media = egui::DragAndDrop::payload::<MediaDrag>(ctx)
            .as_deref()
            .copied()
            .and_then(|MediaDrag(id)| media::asset(self.document(), id))
            .map(|asset| asset.name.to_string());
        let symbol = egui::DragAndDrop::payload::<super::library::SymbolDrag>(ctx)
            .as_deref()
            .copied()
            .and_then(|drag| self.document().symbol(drag.0))
            .map(|s| s.name().to_owned());
        let (Some(pointer), Some(name)) = (ctx.pointer_latest_pos(), media.or(symbol)) else {
            return;
        };
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            egui::Id::NULL.with("media_drag"),
        ));
        let text =
            painter.layout_no_wrap(name, egui::FontId::proportional(12.0), theme::text_strong());
        let at = pointer + egui::vec2(14.0, 10.0);
        let chip = egui::Rect::from_min_size(at, text.size() + egui::vec2(12.0, 8.0));
        painter.rect_filled(chip, 4.0, theme::field());
        painter.rect_stroke(
            chip,
            4.0,
            egui::Stroke::new(1.0, theme::border()),
            egui::StrokeKind::Inside,
        );
        painter.galley(at + egui::vec2(6.0, 4.0), text, Color32::WHITE);
    }
}
