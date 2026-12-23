//! The status bar, document tabs and the bar above the stage.

use crate::workspace::{Mode, Workspace};
use egui::{Align, Layout, Rect, RichText, Ui, vec2};
use flare_menubar::MenuAction;
use flare_ui::chrome;
use flare_ui::icons;
use flare_ui::theme;

use super::*;

/// The height of a control in the status bar, in points: the bar's height less its margin.
const STATUS_CONTROL: f32 = 22.0;

/// Below this width the status bar leaves out the document's size, the pointer and the stroke
/// style's name.
const NARROW_STATUS: f32 = 520.0;

/// Below this width the bar above the stage puts its buttons on a row of their own.
const NARROW_BAR: f32 = 520.0;

/// Space between one document tab and the next, in points.
const TAB_GAP: f32 = 3.0;

impl Workspace {
    // ---- status bar --------------------------------------------------------------------

    pub(crate) fn status_bar(&mut self, ui: &mut Ui) {
        let settings_tip = tr!(self, "bar-document-settings");
        let working = tr!(self, "bar-working");
        let frame_text = tr!(
            self,
            "bar-frame",
            &[
                ("current", &(self.frame + 1).to_string()),
                ("total", &self.scene_frames().to_string()),
            ],
        );
        let hint = self.tool_hint();
        let message = match &self.status {
            Some(status) => RichText::new(status.as_str()).color(theme::warning()),
            None => RichText::new(hint).color(theme::text_dim()),
        };
        // A phone has no room for the document's size, the pointer's place and the stroke style's
        // name beside the frame: they are left out rather than run off the bar's left edge.
        let narrow = ui.available_width() < NARROW_STATUS;
        // The bar is a fixed height; a touch button is taller than that, so its controls are held
        // to the bar's own height instead of hanging below the window.
        ui.spacing_mut().interact_size.y = STATUS_CONTROL;
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // The zoom is in the bar above the stage; here is what the document is made of,
                // and a click opens its settings.
                if !narrow {
                    let stage = self.document().stage();
                    let rate = self.document().frame_rate();
                    let fps = rate.per_second();
                    let facts = format!("{} × {} px · {fps:.2} fps", stage.width(), stage.height())
                        .replace(".00 fps", " fps");
                    if ui
                        .add(
                            egui::Button::new(RichText::new(facts).color(theme::text_dim()))
                                .frame(false),
                        )
                        .on_hover_text(settings_tip)
                        .clicked()
                    {
                        self.perform(MenuAction::DocumentSettings);
                    }
                    ui.separator();
                }
                self.frame_picker_button(ui, RichText::new(frame_text).color(theme::text_dim()));
                if !narrow {
                    ui.separator();
                    let at = match self.pointer_stage {
                        Some(p) => format!("{:.0}, {:.0}", p.x, p.y),
                        None => "-, -".to_owned(),
                    };
                    ui.label(RichText::new(at).color(theme::text_dim()).monospace());
                }
                if let Some(style) = self.stroke_style() {
                    if !narrow {
                        ui.separator();
                        ui.label(
                            RichText::new(self.stroke_style_label(style)).color(theme::text_dim()),
                        );
                    }
                    ui.add(icons::image(style.icon(), 12.0, theme::text_dim()));
                }
                ui.add(icons::image("tool-selection", 12.0, theme::text_disabled()));
                if self.background.mode() == Mode::Threads && self.has_pending_io() {
                    ui.separator();
                    ui.label(RichText::new(working).color(theme::accent()));
                }
                // The message gets what the facts leave, cut short rather than run under them.
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(egui::Label::new(message).truncate());
                });
            });
        });
    }

    // ---- document tabs -----------------------------------------------------------------

    /// The strip above the stage with the open document as a tab.
    pub(crate) fn document_tabs(&mut self, ui: &mut Ui) {
        let tabs = self.tabs();
        let (close_tip, new_tip) = (
            tr!(self, "bar-close-document"),
            tr!(self, "bar-new-document"),
        );
        let (mut switch, mut close, mut add) = (None, None, false);
        let current = tabs.iter().position(|t| t.current);
        let scroll_key = self.top_bar_id.with("tabs-scrolled-to");
        let scrolled_to: Option<(usize, usize)> = ui.data(|d| d.get_temp(scroll_key));
        let at = current.map(|c| (c, tabs.len()));
        // The current tab is scrolled into view when it, or how many tabs there are, changes, but
        // not on every frame, which would fight the person scrolling the strip.
        let reveal = at.is_some() && scrolled_to != at;
        let mut plus_rect = Rect::NOTHING;
        ui.horizontal(|ui| {
            // The "+" stays where it is, beside the strip, however many tabs there are.
            let plus_width = 30.0;
            let strip_width = (ui.available_width() - plus_width).max(60.0);
            let strip =
                Rect::from_min_size(ui.cursor().min, vec2(strip_width, ui.available_height()));
            if ui.rect_contains_pointer(strip) {
                // A wheel turns the strip, as it does a browser's.
                ui.input_mut(|i| {
                    if i.smooth_scroll_delta.x == 0.0 {
                        i.smooth_scroll_delta.x = i.smooth_scroll_delta.y;
                        i.smooth_scroll_delta.y = 0.0;
                    }
                });
            }
            egui::ScrollArea::horizontal()
                .id_salt(scroll_key)
                .max_width(strip_width)
                .auto_shrink([true, true])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        // Tabs sit close together; what is inside each keeps the usual spacing.
                        let inner_gap =
                            std::mem::replace(&mut ui.spacing_mut().item_spacing.x, TAB_GAP);
                        for (index, tab) in tabs.iter().enumerate() {
                            let fill = if tab.current {
                                theme::panel()
                            } else {
                                theme::chrome()
                            };
                            let frame = egui::Frame::new()
                                .fill(fill)
                                .stroke(egui::Stroke::new(1.0, theme::border()))
                                .corner_radius(egui::CornerRadius {
                                    nw: 6,
                                    ne: 6,
                                    sw: 0,
                                    se: 0,
                                })
                                .inner_margin(egui::Margin::symmetric(8, 3))
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.x = inner_gap;
                                    let color = if tab.current {
                                        theme::text()
                                    } else {
                                        theme::text_dim()
                                    };
                                    // One row, with the icon and the name on the same middle.
                                    ui.horizontal(|ui| {
                                        let (_, label) = chrome::icon_and_label(
                                            ui,
                                            "document",
                                            14.0,
                                            RichText::new(&tab.title).color(color),
                                        );
                                        if label.clicked() {
                                            switch = Some(index);
                                        }
                                        if tab.dirty {
                                            ui.label(
                                                RichText::new("\u{25cf}")
                                                    .color(theme::accent())
                                                    .small(),
                                            );
                                        }
                                        if chrome::icon_button(
                                            ui, "close", 10.0, false, true, &close_tip,
                                        )
                                        .clicked()
                                        {
                                            close = Some(index);
                                        }
                                    });
                                });
                            if tab.current && reveal {
                                ui.scroll_to_rect(frame.response.rect, None);
                            }
                        }
                    });
                });
            ui.add_space(4.0);
            let plus = chrome::icon_button(ui, "plus", 12.0, false, true, &new_tip);
            plus_rect = plus.rect;
            if plus.clicked() {
                add = true;
            }
        });
        self.tab_plus = plus_rect;
        if reveal {
            ui.data_mut(|d| d.insert_temp(scroll_key, at));
        }
        if add {
            self.new_tab();
        } else if let Some(index) = close {
            self.close_tab(index);
        } else if let Some(index) = switch {
            self.switch_to_tab(index);
        }
    }

    // ---- stage bar ---------------------------------------------------------------------

    /// The bar above the stage: where you are, and zoom. A bar too narrow for the name and every
    /// button (a phone) puts the buttons in a row of their own under the name, so the name never
    /// runs under them.
    pub(crate) fn stage_bar(&mut self, ui: &mut Ui) {
        let narrow = ui.available_width() < NARROW_BAR;
        ui.horizontal(|ui| {
            let crumbs = self.breadcrumb();
            ui.add(icons::image("scene", 16.0, theme::text_dim()));
            for (depth, name) in crumbs.iter().enumerate() {
                if depth > 0 {
                    ui.add(icons::image("chevron-right", 12.0, theme::text_disabled()));
                }
                let last = depth + 1 == crumbs.len();
                if depth == 0 && self.scene_renaming.is_some() {
                    self.scene_name_editor(ui);
                    continue;
                }
                let label = if last {
                    RichText::new(name).strong()
                } else {
                    RichText::new(name).color(theme::text_dim())
                };
                let crumb = chrome::crumb(ui, label);
                if depth == 0 && crumb.double_clicked() {
                    self.begin_scene_rename();
                } else if crumb.clicked() && !last {
                    self.exit_to_depth(depth);
                    break;
                }
            }
            if !narrow {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    self.stage_bar_buttons(ui);
                });
            }
        });
        if narrow {
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    self.stage_bar_buttons(ui);
                });
            });
        }
    }

    /// The zoom, grid, ruler, snap and camera buttons of the bar above the stage, laid out from
    /// the right.
    fn stage_bar_buttons(&mut self, ui: &mut Ui) {
        let tips = [
            tr!(self, "bar-zoom-in"),
            tr!(self, "bar-zoom-out"),
            tr!(self, "bar-zoom-fit"),
            tr!(self, "bar-camera-preview"),
            tr!(self, "bar-snap"),
            tr!(self, "bar-rulers"),
            tr!(self, "bar-grid"),
        ];
        let [zoom_in, zoom_out, zoom_fit, camera, snap, rulers, grid] = &tips;
        // The menu's own words, which say what a click does now.
        let pasteboard = self.label(MenuAction::TogglePasteboard);
        if chrome::icon_button(ui, "zoom-in", BAR_ICON, false, true, zoom_in).clicked() {
            self.perform(MenuAction::ZoomIn);
        }
        let extent = self.stage_extent();
        let mut percent = self.stage_view.scale(self.stage_panel, extent) * 100.0;
        let before = percent;
        // Only a change made in the field zooms. The field must not pull the shown value into
        // its range by itself: with the window minimized the stage panel has next to no size,
        // the zoom it shows falls under 5%, and pulling that up to 5% zoomed the stage to the
        // limit, which showed as a huge zoom when the window came back.
        let changed = ui
            .add(
                flare_ui::number_field(&mut percent)
                    .range(5.0..=3200.0)
                    .clamp_existing_to_range(false)
                    .speed(2.0)
                    .suffix("%")
                    .fixed_decimals(0),
            )
            .changed();
        if changed && (percent - before).abs() > f32::EPSILON {
            self.set_stage_percent(percent);
        }
        if chrome::icon_button(ui, "zoom-out", BAR_ICON, false, true, zoom_out).clicked() {
            self.perform(MenuAction::ZoomOut);
        }
        if chrome::icon_button(ui, "zoom-fit", BAR_ICON, false, true, zoom_fit).clicked() {
            self.perform(MenuAction::ZoomFit);
        }
        self.rotation_readout(ui);
        if self.has_camera()
            && chrome::icon_button(
                ui,
                "tool-camera",
                BAR_ICON,
                self.camera_preview,
                true,
                camera,
            )
            .clicked()
        {
            self.set_camera_preview(!self.camera_preview);
        }
        if chrome::icon_button(ui, "snap", BAR_ICON, self.display.snap_to_grid, true, snap)
            .clicked()
        {
            self.perform(MenuAction::ToggleSnap);
        }
        if chrome::icon_button(
            ui,
            "ruler",
            BAR_ICON,
            self.display.show_rulers,
            true,
            rulers,
        )
        .clicked()
        {
            self.perform(MenuAction::ToggleRulers);
        }
        // Laid out from the right: the arrow for the grid's settings sits just after it.
        self.grid_settings_button(ui, BAR_ICON);
        if chrome::icon_button(ui, "grid", BAR_ICON, self.display.show_grid, true, grid).clicked() {
            self.perform(MenuAction::ToggleGrid);
        }
        if chrome::icon_button(
            ui,
            "pasteboard",
            BAR_ICON,
            self.display.show_pasteboard,
            true,
            &pasteboard,
        )
        .clicked()
        {
            self.perform(MenuAction::TogglePasteboard);
        }
    }

    /// Shows the stage at `percent` of its real size, about the center of the view.
    pub fn set_stage_percent(&mut self, percent: f32) {
        if !crate::workspace::helpers::stage_panel_usable(self.stage_panel) || !percent.is_finite()
        {
            return;
        }
        let extent = self.stage_extent();
        let current = self.stage_view.scale(self.stage_panel, extent);
        let wanted = (percent / 100.0).max(0.001);
        self.stage_view
            .zoom_center(wanted / current.max(f32::EPSILON), self.stage_panel, extent);
    }
}
