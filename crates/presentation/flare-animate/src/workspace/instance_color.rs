//! The Color Effect section of the Object tab: Animate's Brightness, Tint, Alpha and Advanced on
//! the selected instance. Each keyframe holds its own effect and a motion tween blends one into
//! the next, so a fade or a color change needs no drawing redone.

use egui::Color32;
use flare_core::Rgba8;
use flare_document::ColorEffect;
use flare_tools::color_effect::{color_effect_at, set_color_effect};
use flare_ui::chrome;

use super::*;

/// The styles in the order Animate lists them, with their labels.
const STYLES: [(&str, &str); 5] = [
    ("none", "opt-none"),
    ("brightness", "opt-ce-brightness"),
    ("tint", "opt-ce-tint"),
    ("alpha", "opt-ce-alpha"),
    ("advanced", "opt-ce-advanced"),
];

/// A whole percent from a fraction, as the sliders show it.
fn percent(value: f32) -> i32 {
    // The fraction is validated to ±1, so this cannot overflow.
    (value * 100.0).round() as i32
}

/// A percent slider over `value` (a fraction from `low`% to 100%); whether it changed, and
/// whether it is still held or typed in.
fn amount(ui: &mut egui::Ui, label: &str, value: &mut f32, low: i32) -> (bool, bool) {
    let mut shown = percent(*value);
    let r = chrome::slider(ui, label, &mut shown, low..=100, "%", false);
    if r.changed() {
        *value = shown as f32 / 100.0;
    }
    (r.changed(), r.has_focus() || r.dragged())
}

impl Workspace {
    /// The selected instance and its color effect, when the selection is one instance.
    pub fn selected_color_effect(&self) -> Option<(SpanRef, ColorEffect)> {
        if !self.also_selected.is_empty() {
            return None;
        }
        let (selected, scene) = (self.selected?, self.scene_id()?);
        color_effect_at(self.document(), scene, selected).map(|effect| (selected, effect))
    }

    /// Gives the selected instance another color effect: one undo step.
    pub fn set_selection_color_effect(&mut self, effect: ColorEffect) {
        let (Some(selected), Some(scene)) = (self.selected, self.scene_id()) else {
            return;
        };
        match set_color_effect(self.document(), scene, selected, effect) {
            Ok(Some(commands)) => self.run_batch(commands, "change the color effect"),
            Ok(None) => {}
            Err(error) => self.report(error.to_string()),
        }
    }

    /// The Color Effect section for a selected instance. A style is applied when picked, a value
    /// when its slider or field is let go, so a drag is one undo step.
    pub(super) fn color_effect_section(&mut self, ui: &mut egui::Ui) {
        let Some((at, current)) = self.selected_color_effect() else {
            return;
        };
        if self.color_effect_edit.is_some_and(|(held, _)| held != at) {
            self.color_effect_edit = None;
        }
        let mut effect = self.color_effect_edit.map_or(current, |(_, held)| held);
        if !chrome::section(ui, "fill-color", &tr!(self, "opt-color-effect")) {
            return;
        }
        let (mut changed, mut immediate, mut typing) = (false, false, false);
        let label_of = |ws: &Self, style: &str| {
            let key = STYLES
                .iter()
                .find(|(s, _)| *s == style)
                .map_or("opt-none", |(_, k)| k);
            ws.tr(key)
        };
        let shown = label_of(self, effect.style());
        let labels: Vec<(&str, String)> = STYLES
            .iter()
            .map(|(s, _)| (*s, label_of(self, s)))
            .collect();
        chrome::row(ui, &tr!(self, "opt-style"), |ui| {
            egui::ComboBox::from_id_salt("instance_color_style")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for (style, label) in &labels {
                        let picked = effect.style() == *style;
                        if ui.selectable_label(picked, label).clicked() && !picked {
                            effect = effect.restyled(style).unwrap_or(effect);
                            (changed, immediate) = (true, true);
                        }
                    }
                });
        });
        match &mut effect {
            ColorEffect::None => {}
            ColorEffect::Brightness(value) => {
                let (c, t) = amount(ui, &tr!(self, "opt-ce-brightness"), value, -100);
                (changed, typing) = (changed | c, typing | t);
            }
            ColorEffect::Alpha(value) => {
                let (c, t) = amount(ui, &tr!(self, "opt-ce-alpha"), value, 0);
                (changed, typing) = (changed | c, typing | t);
            }
            ColorEffect::Tint {
                color,
                amount: tint,
            } => {
                let texts = self.color_texts();
                let mut well = Color32::from_rgb(color.r, color.g, color.b);
                chrome::row(ui, &tr!(self, "opt-ce-tint-color"), |ui| {
                    if flare_ui::color_picker::color_button(ui, &mut well, &texts).changed() {
                        let [r, g, b, _] = well.to_array();
                        *color = Rgba8::opaque(r, g, b);
                        changed = true;
                    }
                });
                let (c, t) = amount(ui, &tr!(self, "opt-ce-tint"), tint, 0);
                (changed, typing) = (changed | c, typing | t);
            }
            ColorEffect::Advanced(transform) => {
                // Alpha first, as Animate lists them: a multiplier in percent, then an offset.
                for (channel, key) in [
                    (3, "opt-ce-alpha"),
                    (0, "opt-ce-red"),
                    (1, "opt-ce-green"),
                    (2, "opt-ce-blue"),
                ] {
                    chrome::row(ui, &self.tr(key), |ui| {
                        let mut multiply = percent(transform.multiply[channel]);
                        let m = flare_ui::fields::quiet_number(
                            ui,
                            None,
                            flare_ui::number_field(&mut multiply)
                                .range(-100..=100)
                                .suffix("%"),
                        );
                        if m.changed() {
                            transform.multiply[channel] = multiply as f32 / 100.0;
                            changed = true;
                        }
                        ui.label("+");
                        let mut offset = transform.add[channel].round() as i32;
                        let o = flare_ui::fields::quiet_number(
                            ui,
                            None,
                            flare_ui::number_field(&mut offset).range(-255..=255),
                        );
                        if o.changed() {
                            transform.add[channel] = offset as f32;
                            changed = true;
                        }
                        typing |= m.has_focus() || m.dragged() || o.has_focus() || o.dragged();
                    });
                }
            }
        }
        if effect != ColorEffect::None {
            ui.weak(tr!(self, "opt-ce-tweens"));
        }
        if changed {
            self.color_effect_edit = Some((at, effect));
        }
        let pointer_down = ui.input(|i| i.pointer.any_down());
        if let Some((_, held)) = self.color_effect_edit
            && (immediate || (!pointer_down && !typing))
        {
            self.color_effect_edit = None;
            self.set_selection_color_effect(held);
        }
    }
}
