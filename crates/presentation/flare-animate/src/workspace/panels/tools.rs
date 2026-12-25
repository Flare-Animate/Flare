//! The tool strip and the options of the tool in hand.

use crate::workspace::{Tool, Workspace};
use egui::{Stroke, Ui};
use flare_menubar::MenuAction;
use flare_ui::{chrome, theme};

use super::tool_options_labels::symmetry_key;
use super::tool_slots::{SLOT_GROUPS, Slot, is_extra, name_key, shows_in_strip};
use super::*;

/// The strip is one tool wide unless it is made at least this wide: the default width, a few
/// percent of the window, stays one column at any usual window size.
const TWO_COLUMNS_FROM: f32 = 72.0;

impl Workspace {
    // ---- tools -------------------------------------------------------------------------

    pub(crate) fn tools_panel(&mut self, ui: &mut Ui) {
        // A bar of its own, as Animate's toolbar is: a shade lighter than the page around it,
        // with a thin dark line down its right edge.
        let edge = ui.max_rect();
        ui.painter().rect_filled(edge, 0.0, theme::panel_raised());
        ui.painter().vline(
            edge.right() - 0.5,
            edge.y_range(),
            Stroke::new(1.0, theme::stage_surround()),
        );
        // One column of every tool and the color box is taller than a short window: it scrolls.
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(4.0);
                ui.vertical_centered(|ui| {
                    let mut chosen = self.tool;
                    // Snug cells; two columns when the strip is wide enough for them, else one.
                    ui.spacing_mut().item_spacing = egui::vec2(3.0, 3.0);
                    let cell = TOOL_ICON + 6.0;
                    let columns = if ui.available_width() >= TWO_COLUMNS_FROM {
                        2
                    } else {
                        1
                    };
                    for (index, group) in SLOT_GROUPS.iter().enumerate() {
                        if index > 0 {
                            ui.add_space(3.0);
                            ui.separator();
                            ui.add_space(0.0);
                        }
                        // Tools put in the strip from the "…" list sit just above the dots.
                        let mut slots: Vec<Slot> = group
                            .iter()
                            .copied()
                            .filter(|s| shows_in_strip(s))
                            .collect();
                        if let Some(dots) = slots.iter().position(|s| is_extra(s)) {
                            let pinned = self.pinned_slots();
                            slots.splice(dots..dots, pinned);
                        }
                        for pair in slots.chunks(columns) {
                            ui.horizontal(|ui| {
                                // Centred in the panel: a pair is two buttons wide.
                                let used = cell * pair.len() as f32
                                    + ui.spacing().item_spacing.x * (pair.len() - 1) as f32;
                                ui.add_space(((ui.available_width() - used) / 2.0).max(0.0));
                                for slot in pair {
                                    if let Some(tool) = self.slot_cell(ui, slot) {
                                        chosen = tool;
                                    }
                                }
                            });
                        }
                    }
                    self.set_tool(chosen);
                    self.tool_drag(ui, edge);
                    ui.add_space(4.0);
                    ui.separator();
                    ui.add_space(2.0);
                    self.color_wells(ui);
                    ui.add_space(3.0);
                    self.smooth_under_colors(ui);
                });
            });
    }

    /// Options of the current tool, if it has any.
    pub(crate) fn tool_options(&mut self, ui: &mut Ui) {
        let icon = match self.tool {
            Tool::Select => return self.selection_options(ui),
            Tool::Subselection => "tool-subselection",
            Tool::Magnet => "tool-magnet",
            Tool::AssetWarp => "tool-asset-warp",
            Tool::Width => "tool-width",
            Tool::GradientTransform => "tool-gradient-transform",
            Tool::AddAnchor => "tool-anchor-add",
            Tool::DeleteAnchor => "tool-anchor-delete",
            Tool::ConvertAnchor => "tool-anchor-convert",
            Tool::FreeTransform => "tool-transform",
            Tool::Rectangle => "tool-rectangle",
            Tool::Ellipse => "tool-oval",
            Tool::RectanglePrimitive => "tool-rectangle-primitive",
            Tool::OvalPrimitive => "tool-oval-primitive",
            Tool::Line => "tool-line",
            Tool::Pen => "tool-pen",
            Tool::Text => "tool-text",
            Tool::Hand => "tool-hand",
            Tool::RotateView => "tool-rotate-view",
            Tool::Zoom => "tool-zoom",
            Tool::Eyedropper => "tool-eyedropper",
            Tool::Bucket => "tool-bucket",
            Tool::InkBottle => "tool-ink-bottle",
            Tool::Eraser => "tool-eraser",
            Tool::PolyStar => "tool-polystar",
            Tool::Polygon => "tool-polygon",
            Tool::Lasso => "tool-lasso",
            Tool::PolygonLasso => "tool-lasso-polygon",
            Tool::MagicWand => "tool-magic-wand",
            Tool::Camera => "tool-camera",
            Tool::Bone => "tool-bone",
            Tool::Pencil => "tool-pencil",
            Tool::PaintBrush => "tool-paint-brush",
            Tool::Brush => "tool-brush",
            Tool::Ruler => "tool-ruler",
            Tool::Mirror => "tool-mirror",
            Tool::Blur => "tool-blur",
            Tool::Smudge => "tool-smudge",
            Tool::Warp => "tool-warp-grid",
            Tool::BendLine => "tool-bend-line",
        };
        let title = tr!(self, "tools-title", &[("name", &self.tr(&name_key(icon)))]);
        if !chrome::section(ui, icon, &title) {
            return;
        }
        self.drawing_mode_switch(ui);
        self.stroke_style_options(ui);
        match self.tool {
            Tool::Text => {
                self.character_section(ui, None);
                ui.weak(tr!(self, "tools-help-text"));
            }
            Tool::Pen => {
                ui.weak(tr!(self, "tools-help-pen"));
            }
            Tool::Rectangle | Tool::RectanglePrimitive => {
                let label = tr!(self, "opt-corners");
                chrome::slider(ui, &label, &mut self.rect_radius, 0.0..=1000.0, " px", true);
                ui.weak(tr!(self, "tools-help-drag"));
            }
            Tool::Ellipse | Tool::OvalPrimitive => {
                ui.weak(tr!(self, "tools-help-drag"));
            }
            Tool::PolyStar => {
                let label = tr!(self, "opt-sides");
                chrome::slider(ui, &label, &mut self.poly_sides, 3..=64, "", false);
                chrome::row(ui, &tr!(self, "opt-star"), |ui| {
                    ui.checkbox(&mut self.poly_star, "");
                });
                if self.poly_star {
                    let label = tr!(self, "opt-depth");
                    chrome::slider(ui, &label, &mut self.poly_inner, 0.05..=0.95, "", false);
                }
                ui.weak(tr!(self, "tools-help-polystar"));
            }
            Tool::Polygon => {
                ui.weak(tr!(self, "tools-help-polygon-shape"));
            }
            Tool::Hand => {
                ui.weak(tr!(self, "tools-help-hand"));
            }
            Tool::Magnet => self.magnet_options(ui),
            Tool::AssetWarp => self.asset_warp_options(ui),
            Tool::Width => self.width_options(ui),
            Tool::Warp | Tool::BendLine => self.warp_options(ui),
            Tool::GradientTransform => self.gradient_transform_options(ui),
            Tool::RotateView => self.rotate_view_options(ui),
            Tool::Zoom => {
                ui.weak(tr!(self, "tools-help-zoom"));
            }
            Tool::Eyedropper => {
                ui.weak(tr!(self, "tools-help-eyedropper"));
            }
            Tool::Bucket => {
                self.bucket_options(ui);
                ui.weak(tr!(self, "tools-help-bucket"));
            }
            Tool::InkBottle => {
                ui.weak(tr!(self, "tools-help-ink"));
            }
            Tool::Eraser => self.eraser_options(ui),
            Tool::Pencil => {
                let label = tr!(self, "opt-smoothing");
                chrome::slider(ui, &label, &mut self.smoothing, 0.0..=20.0, "", false);
                self.pencil_pressure_options(ui);
                self.stroke_assists(ui);
                ui.weak(tr!(self, "tools-help-pencil"));
            }
            Tool::PaintBrush => {
                self.paint_brush_options(ui);
                self.stroke_assists(ui);
                ui.weak(tr!(self, "tools-help-paint-brush"));
            }
            Tool::Brush if self.blend_kind().is_some() => self.blend_options(ui),
            Tool::Brush => {
                let label = tr!(self, "opt-size");
                chrome::slider(ui, &label, &mut self.brush_size, 1.0..=200.0, " px", true);
                self.nib_controls(ui);
                let label = tr!(self, "opt-smoothing");
                chrome::slider(ui, &label, &mut self.smoothing, 0.0..=20.0, "", false);
                let label = tr!(self, "opt-light-touch");
                chrome::slider(ui, &label, &mut self.brush_light, 0.0..=1.0, "", false);
                self.brush_stroke_options(ui);
                self.stroke_assists(ui);
                ui.weak(tr!(self, "tools-help-brush"));
            }
            Tool::Ruler => {
                let reading = self.measurement().map_or_else(
                    || tr!(self, "opt-drag-on-stage"),
                    |m| {
                        tr!(
                            self,
                            "opt-ruler-reading",
                            &[
                                ("distance", &format!("{:.1}", m.distance)),
                                ("angle", &format!("{:.1}", m.angle)),
                                ("dx", &format!("{:.1}", m.dx)),
                                ("dy", &format!("{:.1}", m.dy)),
                            ],
                        )
                    },
                );
                chrome::row(ui, &tr!(self, "opt-reading"), |ui| {
                    ui.label(reading);
                });
                ui.weak(tr!(self, "tools-help-ruler"));
            }
            Tool::Mirror => {
                self.mirror_options(ui);
                ui.weak(tr!(self, "tools-help-mirror"));
            }
            Tool::Lasso => {
                let mode = tr!(self, "lasso-fill-mode");
                ui.checkbox(&mut self.lasso_fill, mode);
                self.smooth_button(ui);
                ui.weak(tr!(self, "tools-help-lasso"));
            }
            Tool::Camera => self.camera_options(ui),
            Tool::Bone => self.bone_options(ui),
            Tool::PolygonLasso => {
                ui.weak(tr!(self, "tools-help-polygon"));
            }
            Tool::MagicWand => self.wand_options(ui),
            Tool::Blur | Tool::Smudge => self.blend_options(ui),
            Tool::Line => {
                ui.weak(tr!(self, "tools-help-line"));
            }
            Tool::Select => {}
            Tool::Subselection => {
                ui.weak(tr!(self, "tools-help-subselection"));
            }
            Tool::AddAnchor => {
                ui.weak(tr!(self, "tools-help-add-anchor"));
            }
            Tool::DeleteAnchor => {
                ui.weak(tr!(self, "tools-help-delete-anchor"));
            }
            Tool::ConvertAnchor => {
                ui.weak(tr!(self, "tools-help-convert-anchor"));
            }
            Tool::FreeTransform => {
                ui.weak(tr!(self, "tools-help-free-transform"));
            }
        }
    }

    /// What the current tool does, shown when there is nothing else to say.
    /// The Selection tool's options, as Animate's buttons under its tools: Smooth for the
    /// lines and fills selected.
    fn selection_options(&mut self, ui: &mut Ui) {
        let icon = "tool-selection";
        let title = tr!(self, "tools-title", &[("name", &self.tr(&name_key(icon)))]);
        if chrome::section(ui, icon, &title) {
            self.smooth_button(ui);
        }
    }

    /// Smooth under the colors of the tool strip, as Animate keeps its Smooth and Straighten
    /// there: one click softens the drawing selected, dimmed with none.
    pub(super) fn smooth_under_colors(&mut self, ui: &mut Ui) {
        let hint = format!(
            "{}: {}",
            tr!(self, "menu-item-smooth-shape"),
            tr!(self, "opt-smooth-hint")
        );
        let enabled = self.selection_has_shape();
        let union_hint = format!(
            "{}: {}",
            tr!(self, "menu-item-union-shapes"),
            tr!(self, "opt-union-hint")
        );
        let joins = self.is_enabled(MenuAction::UnionShapes);
        // One above the other, centred under the colors, as the strip may be one tool wide.
        if chrome::icon_button(ui, "stroke-smooth", 16.0, false, enabled, &hint).clicked() {
            self.smooth_selection();
        }
        if chrome::icon_button(ui, "shapes-union", 16.0, false, joins, &union_hint).clicked() {
            self.union_selection();
        }
    }

    /// Smooth (Modify > Shape > Smooth) as a button, dimmed with no shape selected.
    pub(super) fn smooth_button(&mut self, ui: &mut Ui) {
        let label = tr!(self, "menu-item-smooth-shape");
        let button = ui
            .add_enabled(self.selection_has_shape(), egui::Button::new(label))
            .on_hover_text(tr!(self, "opt-smooth-hint"));
        if button.clicked() {
            self.smooth_selection();
        }
    }

    pub(crate) fn tool_hint(&self) -> String {
        let key = match self.tool {
            Tool::Select => "tools-status-selection",
            Tool::Subselection => "tools-status-subselection",
            Tool::Magnet => "tools-status-magnet",
            Tool::AssetWarp => "tools-status-asset-warp",
            Tool::Width => "tools-status-width",
            Tool::GradientTransform => "tools-status-gradient-transform",
            Tool::AddAnchor => "tools-status-add-anchor",
            Tool::DeleteAnchor => "tools-status-delete-anchor",
            Tool::ConvertAnchor => "tools-status-convert-anchor",
            Tool::FreeTransform => "tools-status-free-transform",
            Tool::Rectangle | Tool::RectanglePrimitive => "tools-status-rectangle",
            Tool::Ellipse | Tool::OvalPrimitive => "tools-status-oval",
            Tool::Line => "tools-status-line",
            Tool::Pen => "tools-status-pen",
            Tool::Text => "tools-status-text",
            Tool::Hand => "tools-status-hand",
            Tool::RotateView => "tools-status-rotate-view",
            Tool::Zoom => "tools-status-zoom",
            Tool::Eyedropper => "tools-status-eyedropper",
            Tool::Bucket => "tools-status-bucket",
            Tool::InkBottle => "tools-status-ink",
            Tool::Eraser if self.vector_eraser().is_some() => "tools-status-vector-eraser",
            Tool::Eraser if self.on_raster_layer() => "tools-status-raster-eraser",
            Tool::Eraser => "tools-status-eraser",
            Tool::PolyStar => "tools-status-polystar",
            Tool::Polygon => "tools-status-polygon-shape",
            Tool::Lasso => "tools-status-lasso",
            Tool::PolygonLasso => "tools-status-polygon",
            Tool::MagicWand => "tools-status-magic-wand",
            Tool::Camera => "tools-status-camera",
            Tool::Bone => "tools-status-bone",
            Tool::Pencil => "tools-status-pencil",
            Tool::PaintBrush => "tools-status-paint-brush",
            Tool::Brush if self.on_raster_layer() => "tools-status-raster-brush",
            Tool::Brush => "tools-status-brush",
            Tool::Ruler => "tools-status-ruler",
            Tool::Mirror => "tools-status-mirror",
            Tool::Blur => "tools-status-blur",
            Tool::Smudge => "tools-status-smudge",
            Tool::Warp => "tools-status-warp",
            Tool::BendLine => "tools-status-bend-line",
        };
        self.tr(key)
    }

    /// The brush's nib: its shape, the angle of its long axis and how flat it is.
    fn nib_controls(&mut self, ui: &mut Ui) {
        use flare_tools::brush::{Nib, NibShape};
        let (round, square) = (tr!(self, "opt-nib-round"), tr!(self, "opt-nib-square"));
        self.brush_picker(ui);
        // Choosing a brush above may have changed the nib: read the controls from it.
        let nib = self.brush_shelf.nib();
        let (mut shape, mut angle, mut flatness) = (
            nib.shape(),
            nib.angle_degrees() as f32,
            nib.flatness_percent() as f32,
        );
        chrome::row(ui, &tr!(self, "opt-nib"), |ui| {
            egui::ComboBox::from_id_salt("brush-nib-shape")
                .selected_text(match shape {
                    NibShape::Round => round.as_str(),
                    NibShape::Square => square.as_str(),
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut shape, NibShape::Round, &round);
                    ui.selectable_value(&mut shape, NibShape::Square, &square);
                });
        });
        let label = tr!(self, "opt-angle");
        let mut turn = f64::from(angle);
        chrome::row(ui, &label, |ui| {
            flare_ui::fields::angle_field(ui, &mut turn, 0.0..=359.0);
        });
        angle = turn as f32;
        let label = tr!(self, "opt-flatness");
        chrome::slider(ui, &label, &mut flatness, 1.0..=100.0, " %", false);
        let edited = Nib::new(shape, f64::from(angle), f64::from(flatness));
        if edited != nib {
            self.brush_shelf.set_nib(edited);
        }
        let label = tr!(self, "opt-pressure-response");
        chrome::slider(
            ui,
            &label,
            &mut self.brush_pressure_gamma,
            0.1..=4.0,
            "",
            false,
        );
        self.brush_shelf
            .set_pressure_curve(self.brush_light, self.brush_pressure_gamma);
    }

    /// The steadying, ruler, straight edge and symmetry options the Pencil and Brush share.
    fn stroke_assists(&mut self, ui: &mut Ui) {
        self.steady_options(ui);
        let always = tr!(self, "opt-straight-always");
        chrome::row(ui, &tr!(self, "opt-straight"), |ui| {
            ui.checkbox(&mut self.paint.straight_edge, always);
        });
        chrome::row(ui, &tr!(self, "opt-symmetry"), |ui| {
            self.symmetry_picker(ui);
        });
    }

    fn symmetry_picker(&mut self, ui: &mut Ui) {
        let names = flare_tools::mirror::Symmetry::ALL.map(|mode| self.tr(symmetry_key(mode)));
        let shown = self.tr(symmetry_key(self.paint.symmetry));
        egui::ComboBox::from_id_salt("symmetry")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                for (mode, name) in flare_tools::mirror::Symmetry::ALL.into_iter().zip(&names) {
                    ui.selectable_value(&mut self.paint.symmetry, mode, name);
                }
            });
    }

    /// The Mirror tool's options: the symmetry mode, the axes, and mirror copies.
    fn mirror_options(&mut self, ui: &mut Ui) {
        chrome::row(ui, &tr!(self, "opt-symmetry"), |ui| {
            self.symmetry_picker(ui);
        });
        let extent = self.stage_extent();
        let mut center = self
            .paint
            .symmetry_center
            .unwrap_or_else(|| egui::pos2(extent.x / 2.0, extent.y / 2.0));
        let before = center;
        chrome::row(ui, &tr!(self, "opt-axes-at"), |ui| {
            ui.add(
                flare_ui::number_field(&mut center.x)
                    .prefix("x ")
                    .speed(1.0),
            );
            ui.add(
                flare_ui::number_field(&mut center.y)
                    .prefix("y ")
                    .speed(1.0),
            );
        });
        if center != before && center.x.is_finite() && center.y.is_finite() {
            // Far beyond any stage, and kept small enough for the geometry to stay exact.
            center = center.clamp(egui::pos2(-1.0e6, -1.0e6), egui::pos2(1.0e6, 1.0e6));
            self.paint.symmetry_center = Some(center);
        }
        if ui.small_button(tr!(self, "opt-center-on-stage")).clicked() {
            self.paint.symmetry_center = None;
        }
        let selected = self.has_selection();
        let (copy_lr, copy_tb) = (
            tr!(self, "opt-copy-left-right"),
            tr!(self, "opt-copy-top-bottom"),
        );
        let (flip_h, flip_v) = (
            tr!(self, "opt-flip-horizontal"),
            tr!(self, "opt-flip-vertical"),
        );
        ui.add_enabled_ui(selected, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button(&copy_lr).clicked() {
                    self.mirror_copy_selection(true);
                }
                if ui.button(&copy_tb).clicked() {
                    self.mirror_copy_selection(false);
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button(&flip_h).clicked() {
                    self.perform(MenuAction::FlipHorizontal);
                }
                if ui.button(&flip_v).clicked() {
                    self.perform(MenuAction::FlipVertical);
                }
            });
        });
    }
}
