//! The Properties panel and its tabs.

use crate::workspace::Workspace;
use crate::workspace::{PropsContext, PropsKey, Tool};
use egui::{RichText, Ui};
use flare_menubar::MenuAction;
use flare_ui::chrome;
use flare_ui::icons;
use flare_ui::theme;

impl Workspace {
    // ---- properties --------------------------------------------------------------------

    pub(crate) fn properties_panel(&mut self, ui: &mut Ui) {
        self.props_tabs(ui);
        ui.add_space(4.0);
        let context = self.props_context();
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| match context {
                PropsContext::Object => self.object_tab(ui),
                PropsContext::Frame => self.frame_tab(ui),
                PropsContext::Tool => self.tool_tab(ui),
                PropsContext::Document => self.doc_tab(ui),
                PropsContext::Layer => self.layer_tab(ui),
            });
    }

    /// The tabs over the panel: Tool, Object and Frame. The panel follows what was done last on
    /// its own: a tool picked shows Tool, a selection on the stage Object, a click on a frame or a
    /// tween made Frame, and a click on empty stage the document's settings (Doc, which has no
    /// tab). The layer's settings open from its menu in the timeline (Layer Properties). A click
    /// on a tab shows that one until the selection or the tool changes. Object is dimmed with
    /// nothing selected.
    fn props_tabs(&mut self, ui: &mut Ui) {
        const ORDER: [PropsContext; 3] = [
            PropsContext::Tool,
            PropsContext::Object,
            PropsContext::Frame,
        ];
        let labels = [
            tr!(self, "prop-tab-tool"),
            tr!(self, "prop-tab-object"),
            tr!(self, "prop-tab-frame"),
        ];
        let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
        let current = self.props_context();
        // Doc and Layer have no tab: none is raised while they show.
        let selected = ORDER
            .iter()
            .position(|c| *c == current)
            .unwrap_or(ORDER.len());
        let enabled = [true, self.selection_bounds().is_some(), true];
        if let Some(index) = chrome::segmented_some(ui, &labels, selected, &enabled)
            && let Some(context) = ORDER.get(index)
        {
            self.show_props_context(*context);
        }
    }

    /// What the panel is about now: it follows the selection (see [`PropsContext`]).
    pub(in crate::workspace) fn props_context(&mut self) -> PropsContext {
        if let Some((context, key)) = self.props_forced {
            if key == self.props_key() {
                return context;
            }
            self.props_forced = None;
        }
        // A drawing tool's settings win over the frame selected: drawing with it is what is being
        // done (a click on a frame asks for Frame itself, until the tool or selection changes).
        if self.selection_bounds().is_some() {
            PropsContext::Object
        } else if self.frame_range.is_some() && !self.tool_has_settings() {
            PropsContext::Frame
        } else if self.tool_has_settings() {
            PropsContext::Tool
        } else {
            PropsContext::Document
        }
    }

    /// Whether the tool has settings of its own to show in the Tool tab: the drawing tools.
    fn tool_has_settings(&self) -> bool {
        matches!(
            self.tool,
            Tool::Rectangle
                | Tool::Ellipse
                | Tool::RectanglePrimitive
                | Tool::OvalPrimitive
                | Tool::Line
                | Tool::Pen
                | Tool::Text
                | Tool::PolyStar
                | Tool::Polygon
                | Tool::Pencil
                | Tool::PaintBrush
                | Tool::Brush
                | Tool::Bucket
                | Tool::InkBottle
                | Tool::Eraser
                | Tool::Camera
                | Tool::Bone
                | Tool::Ruler
                | Tool::Mirror
        )
    }

    fn props_key(&self) -> PropsKey {
        PropsKey {
            tool: self.tool,
            selected: self.selected,
            others: self.also_selected.len(),
            frames: self.frame_range,
        }
    }

    /// Asks the panel for `context` until the selection or the tool changes.
    pub(in crate::workspace) fn show_props_context(&mut self, context: PropsContext) {
        self.props_forced = Some((context, self.props_key()));
    }

    pub(crate) fn tool_tab(&mut self, ui: &mut Ui) {
        self.tool_options(ui);
        // The Eraser lays down no paint, so it has no colors to show.
        if self.tool == Tool::Eraser {
            return;
        }
        let (fill, stroke) = tool_paint(self.tool);
        let title = match (fill, stroke) {
            (true, false) => tr!(self, "opt-fill"),
            (false, true) => tr!(self, "opt-stroke"),
            _ => tr!(self, "opt-fill-stroke"),
        };
        if !chrome::section(ui, "fill-color", &title) {
            return;
        }
        if fill {
            self.fill_controls(ui);
        }
        if stroke {
            self.stroke_controls(ui, fill);
        }
    }

    /// The fill color, and the gradient it can run into.
    fn fill_controls(&mut self, ui: &mut Ui) {
        let gradient = tr!(self, "opt-gradient-check");
        let texts = self.color_texts();
        chrome::row(ui, &tr!(self, "opt-fill"), |ui| {
            flare_ui::color_picker::color_button(ui, &mut self.paint.fill, &texts);
            ui.checkbox(&mut self.paint.gradient_enabled, &gradient);
        });
        if self.paint.gradient_enabled {
            self.gradient_controls(ui);
        }
        self.new_shape_picture_controls(ui);
    }

    /// The gradient the paint controls describe: its kind, the To color and direction, its spread,
    /// its colour stops and a strip of the whole ramp. The same controls for new shapes and for the
    /// selected one, which Apply gradient gives it.
    pub(in crate::workspace) fn gradient_controls(&mut self, ui: &mut Ui) {
        let texts = self.color_texts();
        let (linear, radial) = (tr!(self, "opt-linear"), tr!(self, "opt-radial"));
        chrome::row(ui, &tr!(self, "opt-gradient-kind"), |ui| {
            ui.selectable_value(&mut self.paint.gradient_radial, false, &linear);
            ui.selectable_value(&mut self.paint.gradient_radial, true, &radial);
        });
        let vertical = tr!(self, "opt-vertical");
        chrome::row(ui, &tr!(self, "opt-to"), |ui| {
            flare_ui::color_picker::color_button(ui, &mut self.paint.gradient_end, &texts);
            ui.add_enabled(
                !self.paint.gradient_radial,
                egui::Checkbox::new(&mut self.paint.gradient_vertical, &vertical),
            );
        });
        let angle_label = tr!(self, "opt-gradient-angle");
        let radial = self.paint.gradient_radial;
        ui.add_enabled_ui(!radial, |ui| {
            chrome::slider(
                ui,
                &angle_label,
                &mut self.paint.gradient_angle,
                0.0..=359.0,
                "°",
                true,
            );
        });
        let spread_label = tr!(self, "opt-spread");
        let spread_words = [
            (flare_document::Spread::Pad, tr!(self, "opt-spread-pad")),
            (
                flare_document::Spread::Reflect,
                tr!(self, "opt-spread-reflect"),
            ),
            (
                flare_document::Spread::Repeat,
                tr!(self, "opt-spread-repeat"),
            ),
        ];
        chrome::row(ui, &spread_label, |ui| {
            let selected = spread_words
                .iter()
                .find(|(spread, _)| *spread == self.paint.gradient_spread)
                .map_or_else(String::new, |(_, word)| word.clone());
            egui::ComboBox::from_id_salt("gradient_spread")
                .width(90.0)
                .selected_text(selected)
                .show_ui(ui, |ui| {
                    for (spread, word) in &spread_words {
                        ui.selectable_value(&mut self.paint.gradient_spread, *spread, word);
                    }
                });
        });
        ui.weak(tr!(self, "opt-stops"));
        let labels = super::super::fill_stops::StopLabels {
            position: tr!(self, "opt-stop-position"),
            add: tr!(self, "opt-stop-add"),
            remove: tr!(self, "opt-stop-remove"),
            preview: tr!(self, "opt-stop-preview"),
        };
        super::super::fill_stops::editor(ui, &mut self.paint.gradient_inner, &texts, &labels);
        super::super::fill_stops::preview(
            ui,
            self.paint.fill,
            &self.paint.gradient_inner,
            self.paint.gradient_end,
            &labels.preview,
        );
    }

    /// The stroke: its color, width, caps, joins and style. With `optional`, a tool that also
    /// fills, the stroke can be turned off and its settings are dimmed while it is.
    fn stroke_controls(&mut self, ui: &mut Ui, optional: bool) {
        let outline = tr!(self, "opt-outline");
        let (none, round, square) = (
            tr!(self, "opt-cap-none"),
            tr!(self, "opt-round"),
            tr!(self, "opt-square"),
        );
        let (bevel, miter) = (tr!(self, "opt-bevel"), tr!(self, "opt-miter"));
        let texts = self.color_texts();
        chrome::row(ui, &tr!(self, "opt-stroke"), |ui| {
            flare_ui::color_picker::color_button(ui, &mut self.paint.stroke_color, &texts);
            if optional {
                ui.checkbox(&mut self.paint.stroke_enabled, &outline);
            }
        });
        let label = tr!(self, "opt-width");
        ui.add_enabled_ui(self.paint.stroke_enabled || !optional, |ui| {
            chrome::slider(
                ui,
                &label,
                &mut self.paint.stroke_width,
                0.5..=200.0,
                " px",
                true,
            );
        });
        chrome::row(ui, &tr!(self, "opt-cap"), |ui| {
            use flare_document::Cap;
            egui::ComboBox::from_id_salt("cap_menu")
                .width(80.0)
                .selected_text(match self.paint.stroke_cap {
                    Cap::Butt => none.as_str(),
                    Cap::Round => round.as_str(),
                    Cap::Square => square.as_str(),
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.paint.stroke_cap, Cap::Butt, &none);
                    ui.selectable_value(&mut self.paint.stroke_cap, Cap::Round, &round);
                    ui.selectable_value(&mut self.paint.stroke_cap, Cap::Square, &square);
                });
        });
        chrome::row(ui, &tr!(self, "opt-join"), |ui| {
            use flare_document::Join;
            egui::ComboBox::from_id_salt("join_menu")
                .width(80.0)
                .selected_text(match self.paint.stroke_join {
                    Join::Round => round.as_str(),
                    Join::Bevel => bevel.as_str(),
                    Join::Miter => miter.as_str(),
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.paint.stroke_join, Join::Round, &round);
                    ui.selectable_value(&mut self.paint.stroke_join, Join::Bevel, &bevel);
                    ui.selectable_value(&mut self.paint.stroke_join, Join::Miter, &miter);
                });
        });
        chrome::row(ui, &tr!(self, "opt-stroke-style"), |ui| {
            use flare_document::StrokeStyle;
            let current = self.style_label(self.paint.stroke_style);
            egui::ComboBox::from_id_salt("stroke_style_menu")
                .width(80.0)
                .selected_text(current)
                .show_ui(ui, |ui| {
                    for value in StrokeStyle::ALL {
                        let label = self.style_label(value);
                        ui.selectable_value(&mut self.paint.stroke_style, value, label);
                    }
                });
        });
    }

    /// The current frame and layer.
    pub(crate) fn frame_tab(&mut self, ui: &mut Ui) {
        let frame_label = tr!(self, "prop-frame");
        if chrome::section(ui, "playhead", &frame_label) {
            self.frame_facts(ui, &frame_label);
        }
        self.sound_controls(ui);
        if chrome::section(ui, "frame-tween", &tr!(self, "prop-tween")) {
            self.tween_controls(ui);
        }
    }

    /// The playhead's frame, and the layer and exposure under it.
    fn frame_facts(&mut self, ui: &mut Ui, frame_label: &str) {
        chrome::row(ui, frame_label, |ui| {
            ui.label(format!("{} / {}", self.frame + 1, self.scene_frames()));
        });
        let info = self.active_layer().map(|layer| {
            let span = layer
                .span_at(self.frame)
                .map(|s| (s.start(), s.duration().get()));
            (layer.name().to_owned(), span)
        });
        match info {
            Some((name, span)) => {
                let (layer_label, exposure) = (tr!(self, "prop-layer"), tr!(self, "prop-exposure"));
                let span_text = span.map_or_else(
                    || tr!(self, "prop-empty"),
                    |(start, len)| {
                        tr!(
                            self,
                            "prop-exposure-span",
                            &[
                                ("start", &(start + 1).to_string()),
                                ("len", &len.to_string()),
                            ],
                        )
                    },
                );
                chrome::row(ui, &layer_label, |ui| {
                    ui.label(name);
                });
                chrome::row(ui, &exposure, |ui| {
                    if span.is_some() {
                        ui.label(&span_text);
                    } else {
                        ui.weak(&span_text);
                    }
                });
            }
            None => {
                ui.weak(tr!(self, "prop-no-layer"));
            }
        }
    }

    /// Whether the selected span is tweened and by how much it eases, with the controls to change
    /// both. A motion tween moves an instance; a shape tween changes a shape.
    pub(super) fn tween_controls(&mut self, ui: &mut Ui) {
        let action = if self.selection_holds_shape() {
            MenuAction::ToggleShapeTween
        } else {
            MenuAction::ToggleMotionTween
        };
        let name = self.tr(if action == MenuAction::ToggleShapeTween {
            "prop-shape-tween"
        } else {
            "prop-motion-tween"
        });
        let tweened = matches!(
            self.selection_tween(),
            Some(flare_document::Tween::Linear | flare_document::Tween::Shape)
        );
        let mut on = tweened;
        let usable = self.is_enabled(action);
        if ui
            .add_enabled(usable, egui::Checkbox::new(&mut on, name))
            .changed()
        {
            self.perform(action);
        }
        // What the tween eases by, then Edit Ease right here while the frame is tweened: the
        // curve first and the presets under it.
        let summary = if self.selection_property_eases().is_some() {
            tr!(self, "ease-separate")
        } else {
            super::ease_editor::ease_summary(
                self.selection_interp(),
                &tr!(self, "ease-classic"),
                &tr!(self, "ease-custom"),
                &tr!(self, "ease-hold"),
            )
        };
        chrome::row(ui, &tr!(self, "prop-ease"), |ui| {
            ui.add_enabled(tweened, egui::Label::new(summary));
        });
        if tweened {
            self.ease_editor_contents(ui, true);
        }
    }

    /// The document's settings: the stage's size, background and frame rate first and larger,
    /// the turn of the view under them where it is always at hand, and the rest in sections
    /// that fold away (Publish Settings starts folded).
    pub(crate) fn doc_tab(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.add(icons::image("document", 18.0, theme::accent()));
            ui.label(RichText::new(tr!(self, "doc-title")).heading());
        });
        self.stage_head(ui);
        self.view_turn_section(ui);
        self.document_section(ui);
        self.publish_section(ui);
    }

    /// The stage's size, background and frame rate, in a larger type than the rows under them.
    fn stage_head(&mut self, ui: &mut Ui) {
        ui.add_space(4.0);
        ui.scope(|ui| {
            ui.style_mut()
                .text_styles
                .entry(egui::TextStyle::Body)
                .and_modify(|font| font.size += 3.0);
            ui.style_mut()
                .text_styles
                .entry(egui::TextStyle::Button)
                .and_modify(|font| font.size += 3.0);
            let (stage, rate) = (tr!(self, "doc-stage"), tr!(self, "doc-frame-rate"));
            ui.label(RichText::new(stage).strong().color(theme::text()));
            ui.horizontal_wrapped(|ui| self.stage_settings(ui));
            ui.label(RichText::new(rate).strong().color(theme::text()));
            self.fps_field(ui);
        });
    }

    /// The turn of the view, always here: its angle and Upright.
    fn view_turn_section(&mut self, ui: &mut Ui) {
        if chrome::section(ui, "tool-rotate-view", &tr!(self, "view-turn-title")) {
            self.view_turn_controls(ui);
        }
    }

    /// The SWF publish choices, with the button for the rest. Folded until opened.
    fn publish_section(&mut self, ui: &mut Ui) {
        let title = tr!(self, "doc-publish-settings");
        if chrome::folded_section(ui, "file-publish", &title) {
            self.publish_settings_ui(ui);
        }
    }

    /// The facts about the document.
    pub(crate) fn document_section(&mut self, ui: &mut Ui) {
        let title = tr!(self, "doc-details");
        if !chrome::section(ui, "document", &title) {
            return;
        }
        let label = tr!(self, "doc-scenes");
        chrome::row(ui, &label, |ui| {
            ui.label(self.document().scenes().len().to_string());
        });
        let label = tr!(self, "doc-sounds");
        chrome::row(ui, &label, |ui| {
            ui.label(self.document().sounds().len().to_string());
        });
        self.bitmaps_section(ui);
    }
}

/// Whether `tool` uses a fill and a stroke, so the Tool tab shows only those, as Animate's
/// Properties do: the Paint Bucket pours a fill, and the Ink Bottle, the Line and the Pencil lay
/// down only a stroke. A tool that has only a stroke always draws one, so its width is never
/// dimmed behind an Outline box (which showed off, and held the Line's width fixed).
pub(in crate::workspace) fn tool_paint(tool: Tool) -> (bool, bool) {
    match tool {
        Tool::Bucket => (true, false),
        Tool::InkBottle | Tool::Line | Tool::Pencil | Tool::PaintBrush => (false, true),
        _ => (true, true),
    }
}
