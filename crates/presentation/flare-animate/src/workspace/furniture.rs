//! Shortcuts, menus and the stage furniture.

use egui::Key;
use flare_menubar::{MenuAction, MenuEntry};

use super::*;

/// The smallest window the workspace is laid out for, in points: the tool strip and the panels
/// at their usual widths still leave the stage room, and nothing is cut off at the window's edge.
pub const MIN_WINDOW_SIZE: [f32; 2] = flare_ui::scale::LAYOUT_MIN;
/// The room a menu leaves above and below it, so its frame and the bar's edge stay in view.
const MENU_MARGIN: f32 = 24.0;
/// The shortest a scrolling menu is, however small the window.
const MENU_LEAST: f32 = 120.0;

impl Workspace {
    // ---- UI --------------------------------------------------------------------------

    pub fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        flare_ui::theme::set_mode(self.theme_mode);
        self.rejoin_untouched_cut();
        self.bend_settle();
        if !self.chrome_ready {
            flare_ui::theme::apply(&ctx);
            flare_ui::icons::install(&ctx);
            // Cmd/Ctrl with + and - zooms the stage (the Zoom In and Zoom Out shortcuts), never
            // the whole window, as egui would by default.
            ctx.options_mut(|o| o.zoom_with_keyboard = false);
            self.chrome_ready = true;
            self.styled_for = Some(self.theme_mode);
        }
        self.tour_targets.clear();
        self.ensure_palette(&ctx);
        flare_ui::scale::apply(&ctx, self.interface_size);
        let now = ui.input(|i| i.time);
        self.open_dropped(&ctx);
        self.paint_media_drag(&ctx);
        self.drain_background();
        if self.poll_media_import() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        self.advance(now);
        self.ensure_sounds_decoded();
        self.ensure_sounds_stretched();
        self.sync_audio();
        self.autosave(now);
        // Keys act on the document, which Home hides.
        if !self.windows.home {
            self.handle_shortcuts(&ctx);
        }
        // Only a changed document or a moved playhead can make the selection stale; checking it
        // every frame cost time in proportion to the selection times the layers.
        self.refresh_selection();
        self.settle_effects(ctx.cumulative_pass_nr());
        self.ensure_stage_texture(&ctx);

        if self.document_controls_shown() {
            egui::Panel::bottom("status")
                .exact_size(24.0)
                .frame(
                    egui::Frame::new()
                        .fill(flare_ui::theme::chrome())
                        // One point above and below: the bar's buttons are 22 high in its 24.
                        .inner_margin(egui::Margin::symmetric(8, 1)),
                )
                .show(ui, |ui| self.status_bar(ui));
        }
        egui::Panel::top("menu")
            .exact_size(if self.titlebar_inset > 0.0 {
                // macOS draws its window buttons at a fixed place whatever the interface size,
                // so the bar under them keeps the title bar's height on the screen while it can
                // still hold its 22-point buttons.
                (INTEGRATED_TOP_BAR_HEIGHT / ctx.zoom_factor()).max(MIN_INTEGRATED_TOP_BAR)
            } else if self.window_controls {
                INTEGRATED_TOP_BAR_HEIGHT
            } else {
                TOP_BAR_HEIGHT
            })
            .frame(egui::Frame::new().fill(flare_ui::theme::chrome()))
            .show(ui, |ui| self.menu_bar(ui));
        self.apply_phone_arrangement(ui.ctx().content_rect().width());
        if self.document_controls_shown() && !self.panels.collapsed {
            egui::Panel::right("panel_rail")
                .exact_size(rail::rail_width(self.touch))
                .frame(egui::Frame::new().fill(flare_ui::theme::chrome()))
                .show(ui, |ui| {
                    // The strip holds more icons than a short window has room for: it scrolls
                    // rather than running off the bottom edge.
                    egui::ScrollArea::vertical()
                        .id_salt("panel_rail_scroll")
                        .show(ui, |ui| self.panel_rail(ui));
                });
        }
        let gutter = flare_ui::theme::GUTTER as i8;
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(flare_ui::theme::bg())
                    .inner_margin(egui::Margin::same(gutter)),
            )
            .show(ui, |ui| {
                if self.windows.home {
                    self.home_page(ui);
                    return;
                }
                // Laid out in next to no room (the window minimized), the panels would keep that
                // size when it came back: the dock waits for a real window.
                let minimized = ui.ctx().input(|i| i.viewport().minimized == Some(true));
                if flare_dock::too_small_for_panels(ui.available_rect_before_wrap(), minimized) {
                    return;
                }
                if self.panels.collapsed {
                    self.pane_contents(ui, Pane::Stage);
                    return;
                }
                // The dock needs `&mut self` to draw panel contents, so take it out while it runs.
                let mut tree = std::mem::replace(
                    &mut self.panels.layout.tree,
                    egui_tiles::Tree::empty(egui::Id::unique("taken")),
                );
                // Every panel keeps its tab row, a resized window resizes the stage while the
                // panels keep their size, as in Animate, folded stacks stay folded and an
                // expanded one is all that is drawn.
                let sizes = self.fold_sizes();
                let hidden = self.panels.folds.before_drawing(
                    &mut tree,
                    ui.available_rect_before_wrap(),
                    flare_ui::theme::GUTTER,
                    sizes,
                );
                let folds = panel_fold::FoldView::of(&self.panels.folds, &tree);
                tree.ui(
                    &mut Dock {
                        workspace: self,
                        folds,
                    },
                    ui,
                );
                flare_dock::Folds::after_drawing(&mut tree, hidden);
                self.panels.layout.tree = tree;
                self.apply_panel_change();
            });

        if self.document_controls_shown() && !self.panels.collapsed {
            self.panel_flyout(&ctx);
            self.floating_panels(&ctx);
        }
        if !self.windows.home {
            self.paint_follows_selection(&ctx);
        }
        self.preferences_window(&ctx);
        self.graphic_frames_window(&ctx);
        self.lip_sync_window(&ctx);
        self.sound_editor_window(&ctx);
        self.publish_window(&ctx);
        self.increment_instances_window(&ctx);
        self.symbol_dialog_window(&ctx);
        self.video_import_window(&ctx);
        self.movie_scripts_window(&ctx);
        self.ease_editor_window(&ctx);
        self.parent_map_window(&ctx);
        self.palette_window(&ctx);
        self.ensure_language_font(&ctx);
        self.file_windows(&ctx);
        self.close_prompt_window(&ctx);
        self.help_windows(&ctx);
        self.command_palette_window(&ctx);
        self.new_document_window(&ctx);
        self.splash_window(&ctx);
        self.tour_window(&ctx);
        if self.playing {
            ctx.request_repaint();
        }
        // What Flare copies stays in Flare, but the system's clipboard gets a line of text saying
        // so: on Windows a Ctrl+V reaches the window only while the clipboard holds text, so after
        // copying a picture elsewhere (or nothing) Flare's own Paste would never come.
        if std::mem::take(&mut self.clip_to_system) {
            ctx.copy_text(tr!(self, "clip-system-note"));
        }
    }

    pub(super) fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let (toggle, left, right, escape, delete) = ctx.input(|i| {
            (
                !i.modifiers.any() && i.key_pressed(Key::Space),
                !i.modifiers.any() && i.key_pressed(Key::ArrowLeft),
                !i.modifiers.any() && i.key_pressed(Key::ArrowRight),
                i.key_pressed(Key::Escape),
                !i.modifiers.any() && (i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace)),
            )
        });
        self.follow_space_hand(ctx);
        self.press_redo_alternate(ctx);
        // Ctrl, Alt and F-key commands come from the shortcut map, so a rebinding moves them. With
        // a native menu bar the menu owns them and nothing runs here (applying twice).
        self.press_command_chords(ctx);
        self.watch_rotation_tap(ctx);
        self.press_zoom_plus(ctx);
        // The command palette is its own chord, whatever the map says, as in AniCraft. It also
        // closes it, and works over a native menu bar and while it is being typed in. Only
        // Cmd/Ctrl+K itself: Cmd/Ctrl+Alt+K and the rest stay free to bind, and a chord being
        // recorded in the shortcut editor is the editor's.
        let palette_chord = self.shortcut_editor.capturing.is_none()
            && ctx.input_mut(|i| {
                let at = i.events.iter().position(|e| {
                    matches!(e, egui::Event::Key { key: egui::Key::K, pressed: true, modifiers, .. }
                        if modifiers.matches_exact(egui::Modifiers::COMMAND))
                });
                at.map(|n| i.events.remove(n)).is_some()
            });
        if palette_chord {
            self.toggle_palette();
        }
        let typing = ctx.egui_wants_keyboard_input();
        // Letters pick tools, but only when nothing is being typed and no modifier but Shift is
        // held, so they never fight a text field or a shortcut.
        if !typing {
            self.press_tool_keys(ctx);
        }
        // Cmd/Ctrl+C and V arrive as Copy and Paste events. They are not menu accelerators, so
        // text fields keep them; when no field wants the keyboard they act on the selection.
        let (copy, cut, paste) = ctx.input(|i| {
            (
                i.events.iter().any(|e| matches!(e, egui::Event::Copy)),
                i.events.iter().any(|e| matches!(e, egui::Event::Cut)),
                i.events.iter().any(is_paste),
            )
        });
        if !typing {
            // After a click in the timeline these act on its frames (`frame_focus.rs`).
            if copy {
                self.copy_in_focus();
            }
            if cut {
                self.cut_in_focus();
            }
            if paste {
                self.paste_in_focus();
            }
            // On the stage the bar lends the Hand (`tools/hand.rs`); after a click in the
            // timeline it plays and pauses.
            if toggle && self.frame_focus.on_frames {
                self.playing = !self.playing;
            }
            // After a click in the timeline Enter plays and pauses, as Space does (Animate's
            // Control > Play); on the stage it finishes a path or polygon being drawn.
            if self.frame_focus.on_frames && enter_pressed(ctx) {
                self.playing = !self.playing;
            } else if enter_pressed(ctx) {
                self.pen_finish();
                let additive = ctx.input(|i| i.modifiers.shift);
                self.polygon_lasso_finish(additive);
                self.polygon_finish();
            }
            // Animate steps frames with the comma and the period, and the arrow keys nudge the
            // selection by screen pixels instead (issue #213): one press moves one screen
            // pixel, Shift makes it ten, whatever the zoom. With nothing selected the left
            // and right arrows step frames as they did before the nudge, so transport
            // always has a way in.
            let (comma, period) = ctx.input(|i| {
                (
                    !i.modifiers.any() && i.key_pressed(Key::Comma),
                    !i.modifiers.any() && i.key_pressed(Key::Period),
                )
            });
            let (nudge_left, nudge_right, nudge_up, nudge_down, coarse) = ctx.input(|i| {
                (
                    i.key_pressed(Key::ArrowLeft),
                    i.key_pressed(Key::ArrowRight),
                    i.key_pressed(Key::ArrowUp),
                    i.key_pressed(Key::ArrowDown),
                    i.modifiers.shift_only(),
                )
            });
            if !(nudge_left || nudge_right || nudge_up || nudge_down)
                || self.selection_all().is_empty()
            {
                if left || comma {
                    self.set_frame(self.frame.saturating_sub(1));
                }
                if right || period {
                    self.set_frame(self.frame.saturating_add(1));
                }
            } else {
                self.nudge_selection(
                    nudge_right as i32 - nudge_left as i32,
                    nudge_down as i32 - nudge_up as i32,
                    coarse,
                );
            }
        }
        // Delete only gives way to a text field being edited: a button that kept the focus after a
        // click must not swallow it.
        if delete && !ctx.text_edit_focused() {
            if self.pen.is_active() {
                self.pen_remove_last();
            } else if self.wand_clear() {
                // The picked pixels went; the bitmap stays.
            } else if self.tool == Tool::Subselection && self.delete_selected_anchor() {
                // The chosen point went; the shape stays.
            } else if self.frame_focus.on_frames && self.delete_empty_frames() {
                // The empty frames went, and the keyframes after them moved up.
            } else {
                self.delete_selection();
            }
        }
        if escape && !self.windows.palette {
            // Escape in the palette only closes it; the drags underneath wait.
            self.cancel_drag();
            self.pen_cancel();
            self.wand_drop();
        }
    }

    /// One menu item for `action`: greyed out when it cannot run, runs it when clicked.
    pub(super) fn action_item(&mut self, ui: &mut egui::Ui, action: MenuAction) {
        let enabled = self.is_enabled(action);
        let tint = if enabled {
            flare_ui::theme::text()
        } else {
            flare_ui::theme::text_disabled()
        };
        let label = self.label(action);
        let mut button = match action.icon() {
            Some(icon) => {
                egui::Button::image_and_text(flare_ui::icons::image(icon, 14.0, tint), label)
            }
            None => egui::Button::new(label),
        };
        // The shortcut, or for a tool the key that picks it, right-aligned in the item.
        if let Some(text) = self.shortcut_label(action) {
            button = button.shortcut_text(text);
        }
        let mut response = ui.add_enabled(enabled, button);
        if !enabled && let Some(why) = self.unavailable_here(action) {
            response = response.on_disabled_hover_text(why);
        }
        if response.clicked() {
            self.perform(action);
            ui.close();
        }
    }

    /// Why `action` can never run on this surface, for its dimmed menu item.
    fn unavailable_here(&self, action: MenuAction) -> Option<String> {
        (cfg!(target_arch = "wasm32") && action == MenuAction::ImportVideo)
            .then(|| tr!(self, "video-browser"))
    }

    /// The entries of one menu, with a menu inside it opened as its own. On a touch screen a menu
    /// taller than the window (the Window menu on a phone) scrolls, so its last entries are
    /// reachable by a finger; with a pointer every menu is drawn whole.
    pub(super) fn menu_entries(&mut self, ui: &mut egui::Ui, entries: &[MenuEntry]) {
        if !self.touch {
            return self.menu_entry_list(ui, entries);
        }
        let room = (ui.ctx().content_rect().height() - MENU_MARGIN).max(MENU_LEAST);
        egui::ScrollArea::vertical()
            .id_salt(("menu-entries", entries.len()))
            .max_height(room)
            .show(ui, |ui| self.menu_entry_list(ui, entries));
    }

    fn menu_entry_list(&mut self, ui: &mut egui::Ui, entries: &[MenuEntry]) {
        for entry in entries {
            match entry {
                MenuEntry::Action(action) => self.action_item(ui, *action),
                MenuEntry::Separator => {
                    ui.separator();
                }
                MenuEntry::Mock(label) => {
                    ui.add_enabled(false, egui::Button::new(self.mock_label(label)))
                        .on_disabled_hover_text(flare_ui::chrome::NOT_YET);
                }
                MenuEntry::Submenu(title, inner) => {
                    ui.menu_button(self.submenu_title(title), |ui| self.menu_entries(ui, inner));
                }
            }
        }
    }

    /// The menu on a right click of the Play button: where Test Movie is, one click from Play.
    pub(super) fn transport_menu(&mut self, ui: &mut egui::Ui) {
        let enabled = self.is_enabled(MenuAction::TestMovie);
        if ui
            .add_enabled(enabled, egui::Button::new(tr!(self, "bar-test-movie")))
            .on_hover_text(tr!(self, "bar-test-movie-tip"))
            .clicked()
        {
            self.perform(MenuAction::TestMovie);
            ui.close();
        }
    }
}

/// Whether `event` asks for a paste: the clipboard's text, a picture on it (no text on the system's
/// clipboard, so Flare's own clipboard is what is meant), or Cmd/Ctrl+V as a bare key, which some
/// windowing sends when the clipboard holds nothing at all.
fn is_paste(event: &egui::Event) -> bool {
    match event {
        egui::Event::Paste(_) | egui::Event::PasteImage(_) => true,
        egui::Event::Key {
            key: Key::V,
            pressed: true,
            modifiers,
            ..
        } => modifiers.command_only(),
        _ => false,
    }
}
