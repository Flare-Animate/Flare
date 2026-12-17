//! The Properties panel when something is selected on the stage: what it is, where it is, and how
//! it is painted. A shape's fill and stroke are edited here, on the shape; an instance shows its
//! symbol and how it plays.

use crate::workspace::{ShapePaintEdit, Workspace};
use egui::{Color32, RichText, Ui};
use flare_core::Rgba8;
use flare_document::{Cap, Content, Join, Shape, Stroke as ShapeStroke, StrokeStyle, SymbolKind};
use flare_tools::ops::{self, SpanRef};
use flare_ui::{chrome, icons, theme};

/// What the selection is, when it is one thing.
enum Picked {
    Shape(SpanRef, Shape),
    Instance {
        id: flare_core::SymbolId,
        name: String,
        kind: SymbolKind,
    },
    Other,
}

fn rgba(color: Color32) -> Rgba8 {
    let c = color.to_array();
    Rgba8::new(c[0], c[1], c[2], c[3])
}

fn color32(color: Rgba8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r, color.g, color.b, color.a)
}

impl Workspace {
    /// The panel for a selection on the stage.
    pub(crate) fn object_tab(&mut self, ui: &mut Ui) {
        let Some(bounds) = self.selection_bounds() else {
            chrome::empty_state(ui, "tool-selection", &tr!(self, "opt-nothing-selected"));
            let hint = tr!(self, "opt-select-something");
            ui.vertical_centered(|ui| ui.weak(hint));
            return;
        };
        let count = self.selection_all().len();
        let picked = self.picked_object(count);
        let title = match &picked {
            Picked::Shape(_, shape) if shape.text().is_some() => tr!(self, "opt-title-text"),
            Picked::Shape(..) => tr!(self, "opt-title-shape"),
            Picked::Instance { .. } => tr!(self, "opt-title-instance"),
            Picked::Other if count == 1 => tr!(self, "opt-title-selection"),
            Picked::Other => tr!(
                self,
                "opt-title-selection-count",
                &[("count", &count.to_string())],
            ),
        };
        ui.horizontal(|ui| {
            ui.add(icons::image("tool-selection", 18.0, theme::accent()));
            ui.label(RichText::new(title).heading());
        });
        if let Picked::Instance { id, name, kind } = &picked {
            self.instance_section(ui, *id, name, *kind);
        }
        self.position_size_section(ui, bounds);
        // The tween the selected object's span carries is reached from the object, not only from
        // a frame selection, so the picker and curve preview are where the person already is.
        if count == 1 && self.selection_tween().is_some() {
            chrome::section(ui, "frame-tween", &tr!(self, "prop-tween"));
            self.tween_controls(ui);
        }
        match &picked {
            Picked::Shape(at, shape) => {
                if let Some(source) = shape.text() {
                    self.character_section(ui, Some(source));
                }
                self.shape_paint_section(ui, *at, shape);
            }
            Picked::Instance { .. } => {
                self.looping_section(ui);
                self.lip_sync_section(ui);
                self.color_effect_section(ui);
                let none = tr!(self, "opt-none");
                for (icon, title, label) in [
                    ("eye", "opt-display", "opt-blend"),
                    ("gradient", "opt-filters", "opt-filters"),
                ] {
                    chrome::section(ui, icon, &self.tr(title));
                    chrome::row(ui, &self.tr(label), |ui| {
                        ui.add_enabled(false, egui::Button::new(&none))
                            .on_disabled_hover_text(chrome::NOT_YET);
                    });
                }
            }
            Picked::Other => {}
        }
    }

    fn picked_object(&self, count: usize) -> Picked {
        if count != 1 {
            return Picked::Other;
        }
        let (Some(at), Some(scene)) = (self.selected, self.scene_id()) else {
            return Picked::Other;
        };
        match ops::find_element(self.document(), scene, at) {
            Some(Content::Shape(shape)) => Picked::Shape(at, shape.clone()),
            Some(Content::Instance(instance)) => {
                self.document()
                    .symbol(instance.symbol())
                    .map_or(Picked::Other, |symbol| Picked::Instance {
                        id: symbol.id(),
                        name: symbol.name().to_owned(),
                        kind: symbol.kind(),
                    })
            }
            _ => Picked::Other,
        }
    }

    /// Which symbol an instance is of, and the way to edit it.
    fn instance_section(
        &mut self,
        ui: &mut Ui,
        id: flare_core::SymbolId,
        name: &str,
        kind: SymbolKind,
    ) {
        chrome::section(ui, "symbol-movie-clip", &tr!(self, "opt-instance"));
        chrome::row(ui, &tr!(self, "opt-symbol"), |ui| {
            ui.label(name);
        });
        let label_of = |ws: &Self, kind: SymbolKind| {
            ws.tr(match kind {
                SymbolKind::Graphic => "opt-kind-graphic",
                SymbolKind::MovieClip => "opt-kind-movie-clip",
                SymbolKind::Button => "opt-kind-button",
            })
        };
        let mut chosen = kind;
        chrome::row(ui, &tr!(self, "opt-type"), |ui| {
            egui::ComboBox::from_id_salt("instance_kind")
                .selected_text(label_of(self, kind))
                .show_ui(ui, |ui| {
                    for option in [
                        SymbolKind::Graphic,
                        SymbolKind::MovieClip,
                        SymbolKind::Button,
                    ] {
                        ui.selectable_value(&mut chosen, option, label_of(self, option));
                    }
                });
        });
        if chosen != kind {
            self.set_symbol_kind(id, chosen);
        }
        if ui.button(tr!(self, "opt-edit-symbol")).clicked() {
            self.perform(flare_menubar::MenuAction::EditSymbol);
        }
    }

    /// Position and size of the selection, editable.
    fn position_size_section(&mut self, ui: &mut Ui, bounds: egui::Rect) {
        chrome::section(ui, "stage-size", &tr!(self, "opt-position-size"));
        let mut v = self.object_edit.unwrap_or([
            bounds.min.x,
            bounds.min.y,
            bounds.width(),
            bounds.height(),
        ]);
        let mut changed = false;
        let mut done = false;
        for (label, a, b) in [("opt-position", 0, 1), ("opt-size", 2, 3)] {
            chrome::row(ui, &self.tr(label), |ui| {
                for i in [a, b] {
                    let r = ui.add(flare_ui::number_field(&mut v[i]).speed(0.5).max_decimals(1));
                    changed |= r.changed();
                    done |= r.drag_stopped() || r.lost_focus();
                }
            });
        }
        if changed {
            self.object_edit = Some(v);
        }
        // Applied on release or Enter, so scrubbing a value is a single undo step.
        if done && let Some(v) = self.object_edit.take() {
            self.set_selection_bounds(egui::Rect::from_min_size(
                egui::pos2(v[0], v[1]),
                egui::vec2(v[2], v[3]),
            ));
        }
    }

    /// The fill and stroke of the selected shape, changed on the shape itself. A color is applied
    /// when the picker is let go, a number when it is, so each change is one undo step.
    fn shape_paint_section(&mut self, ui: &mut Ui, at: SpanRef, shape: &Shape) {
        if self.shape_paint_edit.is_some_and(|e| e.at != at) {
            self.shape_paint_edit = None;
        }
        let stroke = shape.stroke();
        let mut e = self.shape_paint_edit.unwrap_or(ShapePaintEdit {
            at,
            fill: color32(shape.fill()),
            fill_changed: false,
            outline: stroke.is_some(),
            color: stroke.map_or(self.paint.stroke_color, |s| color32(s.color())),
            width: stroke.map_or(self.paint.stroke_width, |s| s.width() as f32),
            cap: stroke.map_or(self.paint.stroke_cap, |s| s.cap()),
            join: stroke.map_or(self.paint.stroke_join, |s| s.join()),
            style: stroke.map_or(self.paint.stroke_style, |s| s.style()),
            stroke_changed: false,
        });
        chrome::section(ui, "fill-color", &tr!(self, "opt-fill-stroke"));
        let (gradient_word, outline_word) = (tr!(self, "opt-gradient"), tr!(self, "opt-outline"));
        let texts = self.color_texts();
        let (none, round, square) = (
            tr!(self, "opt-cap-none"),
            tr!(self, "opt-round"),
            tr!(self, "opt-square"),
        );
        let (bevel, miter) = (tr!(self, "opt-bevel"), tr!(self, "opt-miter"));
        let (mut changed, mut immediate, mut typing) = (false, false, false);
        chrome::row(ui, &tr!(self, "opt-fill"), |ui| {
            if flare_ui::color_picker::color_button(ui, &mut e.fill, &texts).changed() {
                e.fill_changed = true;
                changed = true;
            }
            if shape.gradient().is_some() && !e.fill_changed {
                ui.weak(&gradient_word);
            }
        });
        self.shape_fill_extras(ui, at);
        chrome::row(ui, &tr!(self, "opt-stroke"), |ui| {
            if flare_ui::color_picker::color_button(ui, &mut e.color, &texts).changed() {
                e.stroke_changed = true;
                changed = true;
            }
            if ui.checkbox(&mut e.outline, &outline_word).changed() {
                e.stroke_changed = true;
                changed = true;
                immediate = true;
            }
        });
        chrome::row(ui, &tr!(self, "opt-width"), |ui| {
            let r = ui.add_enabled(
                e.outline,
                flare_ui::number_field(&mut e.width)
                    .range(0.5..=200.0)
                    .suffix(" px"),
            );
            if r.changed() {
                e.stroke_changed = true;
                changed = true;
            }
            typing |= r.has_focus() || r.dragged();
        });
        chrome::row(ui, &tr!(self, "opt-cap"), |ui| {
            egui::ComboBox::from_id_salt("shape_cap")
                .width(80.0)
                .selected_text(match e.cap {
                    Cap::Butt => none.as_str(),
                    Cap::Round => round.as_str(),
                    Cap::Square => square.as_str(),
                })
                .show_ui(ui, |ui| {
                    for (value, label) in [
                        (Cap::Butt, &none),
                        (Cap::Round, &round),
                        (Cap::Square, &square),
                    ] {
                        if ui.selectable_value(&mut e.cap, value, label).changed() {
                            e.stroke_changed = true;
                            changed = true;
                            immediate = true;
                        }
                    }
                });
        });
        chrome::row(ui, &tr!(self, "opt-join"), |ui| {
            egui::ComboBox::from_id_salt("shape_join")
                .width(80.0)
                .selected_text(match e.join {
                    Join::Round => round.as_str(),
                    Join::Bevel => bevel.as_str(),
                    Join::Miter => miter.as_str(),
                })
                .show_ui(ui, |ui| {
                    for (value, label) in [
                        (Join::Round, &round),
                        (Join::Bevel, &bevel),
                        (Join::Miter, &miter),
                    ] {
                        if ui.selectable_value(&mut e.join, value, label).changed() {
                            e.stroke_changed = true;
                            changed = true;
                            immediate = true;
                        }
                    }
                });
        });
        chrome::row(ui, &tr!(self, "opt-stroke-style"), |ui| {
            egui::ComboBox::from_id_salt("shape_stroke_style")
                .width(80.0)
                .selected_text(self.style_label(e.style))
                .show_ui(ui, |ui| {
                    for value in StrokeStyle::ALL {
                        let label = self.style_label(value);
                        if ui.selectable_value(&mut e.style, value, label).changed() {
                            e.stroke_changed = true;
                            changed = true;
                            immediate = true;
                        }
                    }
                });
        });
        if changed {
            self.shape_paint_edit = Some(e);
        }
        let pointer_down = ui.input(|i| i.pointer.any_down());
        if let Some(edit) = self.shape_paint_edit
            && (immediate || (!pointer_down && !typing))
        {
            self.shape_paint_edit = None;
            self.apply_shape_paint(edit);
        }
    }

    pub(super) fn style_label(&self, style: StrokeStyle) -> String {
        match style {
            StrokeStyle::Solid => tr!(self, "opt-solid"),
            StrokeStyle::Dashed => tr!(self, "opt-dashed"),
            StrokeStyle::Dotted => tr!(self, "opt-dotted"),
            StrokeStyle::Stipple => tr!(self, "opt-stipple"),
            StrokeStyle::Hatched => tr!(self, "opt-hatched"),
            StrokeStyle::Ragged => tr!(self, "opt-ragged"),
            StrokeStyle::Herringbone => tr!(self, "opt-herringbone"),
            StrokeStyle::Rope => tr!(self, "opt-rope"),
            StrokeStyle::Zigzag => tr!(self, "opt-zigzag"),
        }
    }

    /// Gives the shape the paint that was chosen in the panel: one undo step.
    fn apply_shape_paint(&mut self, edit: ShapePaintEdit) {
        let Some(scene) = self.scene_id() else { return };
        let stroke = if edit.stroke_changed {
            if edit.outline {
                match ShapeStroke::new(f64::from(edit.width), rgba(edit.color)) {
                    Ok(stroke) => Some(Some(
                        stroke
                            .with_cap(edit.cap)
                            .with_join(edit.join)
                            .with_style(edit.style),
                    )),
                    Err(error) => return self.report(error.to_string()),
                }
            } else {
                Some(None)
            }
        } else {
            None
        };
        let fill = edit.fill_changed.then(|| rgba(edit.fill));
        if let Some(commands) = ops::restyle(self.document(), scene, edit.at, fill, stroke) {
            let label = tr!(self, "opt-change-paint");
            self.run_batch(commands, &label);
        }
    }
}

impl Workspace {
    /// The gradient and picture fills of the selected shape. The gradient is the one the paint
    /// controls describe, and Apply gradient gives it to the shape; a picture from the library
    /// is placed at the shape's top-left corner, tiled or once, and applied the same way.
    pub(in crate::workspace) fn shape_fill_extras(&mut self, ui: &mut Ui, at: SpanRef) {
        let gradient = tr!(self, "opt-gradient-check");
        let mut enabled = self.paint.gradient_enabled;
        if ui.checkbox(&mut enabled, &gradient).changed() {
            self.paint.gradient_enabled = enabled;
        }
        if self.paint.gradient_enabled {
            self.gradient_controls(ui);
            let apply = tr!(self, "opt-apply-gradient");
            if ui.button(apply).clicked() {
                self.apply_gradient_to_shape(at);
            }
        }
        let pictures: Vec<(flare_core::BitmapId, String)> = self
            .document()
            .bitmaps()
            .iter()
            .map(|bitmap| (bitmap.id(), bitmap.name().to_owned()))
            .collect();
        let (picture, choose, none) = (
            tr!(self, "opt-picture"),
            tr!(self, "opt-picture-choose"),
            tr!(self, "opt-picture-none"),
        );
        let (tiled, smooth, apply) = (
            tr!(self, "opt-tiled"),
            tr!(self, "opt-smooth"),
            tr!(self, "opt-apply-picture"),
        );
        chrome::row(ui, &picture, |ui| {
            let selected = self
                .paint
                .picture
                .and_then(|id| pictures.iter().find(|(known, _)| *known == id))
                .map_or_else(|| choose.clone(), |(_, name)| name.clone());
            egui::ComboBox::from_id_salt("shape_picture")
                .width(120.0)
                .selected_text(selected)
                .show_ui(ui, |ui| {
                    if pictures.is_empty() {
                        ui.weak(&none);
                    }
                    for (id, name) in &pictures {
                        ui.selectable_value(&mut self.paint.picture, Some(*id), name);
                    }
                });
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.paint.picture_tiled, &tiled);
            ui.checkbox(&mut self.paint.picture_smooth, &smooth);
        });
        ui.add_enabled_ui(self.paint.picture.is_some(), |ui| {
            if ui.button(apply).clicked() {
                self.apply_picture_to_shape(at);
            }
        });
    }

    /// Gives the shape the gradient the paint controls describe, across its outline: one undo step.
    pub(in crate::workspace) fn apply_gradient_to_shape(&mut self, at: SpanRef) {
        let Some(scene) = self.scene_id() else { return };
        if !self.paint.gradient_radial && self.paint.gradient_angle != 0.0 {
            return self.apply_angled_gradient(at);
        }
        let fill = self.bucket_fill();
        if let Some(commands) = flare_tools::paint::fill(self.document(), scene, at, fill) {
            let label = tr!(self, "opt-apply-gradient");
            self.run_batch(commands, &label);
        }
    }

    /// Gives the shape the linear gradient laid across its bounds at the angle chosen.
    fn apply_angled_gradient(&mut self, at: SpanRef) {
        let Some(scene) = self.scene_id() else { return };
        let spec = flare_tools::paint::FillSpec::AngledGradient {
            degrees: f64::from(self.paint.gradient_angle),
            length_percent: 100.0,
            spread: self.paint.gradient_spread,
            stops: self.paint_stops(),
        };
        match flare_tools::paint::set_fill(self.document(), scene, at, &spec) {
            Ok(Some(commands)) => {
                let label = tr!(self, "opt-apply-gradient");
                self.run_batch(commands, &label);
            }
            Ok(None) => {}
            Err(error) => self.report(error.to_string()),
        }
    }

    /// Gives the shape the chosen library picture as its fill: one undo step.
    pub(in crate::workspace) fn apply_picture_to_shape(&mut self, at: SpanRef) {
        let Some(scene) = self.scene_id() else { return };
        let Some(bitmap) = self.paint.picture else {
            let message = tr!(self, "tools-picture-needed");
            return self.report(message);
        };
        let origin = flare_tools::ops::span_bounds(self.document(), scene, at)
            .map_or((0.0, 0.0), |bounds| {
                (f64::from(bounds.min.x), f64::from(bounds.min.y))
            });
        let placed = glamx::DAffine2::from_translation(glamx::DVec2::new(origin.0, origin.1));
        let transform = match flare_core::Transform2D::new(placed) {
            Ok(transform) => transform,
            Err(error) => return self.report(error.to_string()),
        };
        let spec = flare_tools::paint::FillSpec::Bitmap {
            bitmap,
            transform,
            tiled: self.paint.picture_tiled,
            smooth: self.paint.picture_smooth,
        };
        match flare_tools::paint::set_fill(self.document(), scene, at, &spec) {
            Ok(Some(commands)) => {
                let label = tr!(self, "opt-apply-picture");
                self.run_batch(commands, &label);
            }
            Ok(None) => {}
            Err(error) => self.report(error.to_string()),
        }
    }
}
