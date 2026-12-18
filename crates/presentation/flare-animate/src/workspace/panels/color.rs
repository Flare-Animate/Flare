//! The Color panel.

use crate::workspace::{ColorTarget, Tool, Workspace};
use egui::{Color32, Ui, Vec2};
use flare_ui::chrome;
use flare_ui::theme;

use super::*;
use crate::workspace::gradient_ramp::{StopPick, ramp};

/// Swatches offered by the color panel.
const SWATCHES: [[u8; 3]; 24] = [
    [0, 0, 0],
    [64, 64, 64],
    [128, 128, 128],
    [192, 192, 192],
    [255, 255, 255],
    [232, 69, 60],
    [244, 129, 48],
    [248, 190, 52],
    [252, 238, 90],
    [160, 210, 70],
    [60, 176, 90],
    [38, 166, 154],
    [40, 190, 220],
    [60, 130, 240],
    [76, 80, 220],
    [140, 82, 220],
    [200, 80, 200],
    [236, 90, 150],
    [120, 72, 48],
    [170, 120, 80],
    [226, 190, 150],
    [24, 40, 80],
    [16, 70, 60],
    [90, 20, 40],
];

impl Workspace {
    // ---- color -------------------------------------------------------------------------

    /// The names Flare's color picker shows, in the person's language.
    pub(crate) fn color_texts(&self) -> flare_ui::color_picker::ColorTexts {
        let channel =
            |short: String, name: String| flare_ui::color_picker::ChannelText { short, name };
        flare_ui::color_picker::ColorTexts {
            hue: channel(tr!(self, "col-hue-short"), tr!(self, "col-hue")),
            saturation: channel(
                tr!(self, "col-saturation-short"),
                tr!(self, "col-saturation"),
            ),
            brightness: channel(
                tr!(self, "col-brightness-short"),
                tr!(self, "col-brightness"),
            ),
            alpha: channel(tr!(self, "col-alpha-short"), tr!(self, "col-alpha")),
            red: channel(tr!(self, "col-red-short"), tr!(self, "col-red")),
            green: channel(tr!(self, "col-green-short"), tr!(self, "col-green")),
            blue: channel(tr!(self, "col-blue-short"), tr!(self, "col-blue")),
        }
    }

    pub(crate) fn color_panel(&mut self, ui: &mut Ui) {
        // The gradient's last colour is one of its stops now, picked on the ramp.
        if self.color_target == ColorTarget::GradientEnd {
            self.color_target = ColorTarget::Fill;
            self.paint.gradient_enabled = true;
            self.paint.gradient_pick = StopPick::End;
        }
        ui.horizontal(|ui| {
            for (target, icon, hint) in [
                (ColorTarget::Fill, "fill-color", "col-edit-fill"),
                (ColorTarget::Stroke, "stroke-color", "col-edit-stroke"),
            ] {
                let hint = self.tr(hint);
                if chrome::icon_button(ui, icon, BAR_ICON, self.color_target == target, true, &hint)
                    .clicked()
                {
                    self.color_target = target;
                }
            }
            ui.weak(self.tr(match self.color_target {
                ColorTarget::Stroke => "col-stroke",
                _ => "col-fill",
            }));
        });
        if self.color_target == ColorTarget::Fill {
            self.fill_type_and_ramp(ui);
        }
        let (hex_label, swatches) = (tr!(self, "col-hex"), tr!(self, "col-swatches"));
        let texts = self.color_texts();
        let target = self.picked_color_mut();
        flare_ui::color_picker::color_picker(ui, target, &texts);
        ui.add_space(4.0);
        chrome::row(ui, &hex_label, |ui| {
            let c = *self.picked_color_mut();
            let current = format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b());
            let mut text = self.hex_buffer.clone().unwrap_or_else(|| current.clone());
            let response = ui.add(egui::TextEdit::singleline(&mut text).desired_width(80.0));
            if response.changed() {
                if let Some(parsed) = parse_hex(&text) {
                    *self.picked_color_mut() =
                        Color32::from_rgba_unmultiplied(parsed.r(), parsed.g(), parsed.b(), c.a());
                }
                self.hex_buffer = Some(text);
            }
            if !response.has_focus() {
                self.hex_buffer = None;
            }
        });
        ui.add_space(4.0);
        ui.weak(swatches);
        let chosen = ui
            .horizontal_wrapped(|ui| {
                let mut chosen = None;
                for [r, g, b] in SWATCHES {
                    let color = Color32::from_rgb(r, g, b);
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::splat(18.0), egui::Sense::click());
                    ui.painter().rect_filled(rect, 3.0, color);
                    ui.painter().rect_stroke(
                        rect,
                        3.0,
                        egui::Stroke::new(
                            1.0,
                            if response.hovered() {
                                Color32::WHITE
                            } else {
                                theme::border()
                            },
                        ),
                        egui::StrokeKind::Inside,
                    );
                    if response.clicked() {
                        chosen = Some(color);
                    }
                }
                chosen
            })
            .inner;
        if let Some(color) = chosen {
            *self.picked_color_mut() = color;
        }
        ui.add_space(6.0);
        let (pick_hint, none_hint) = (tr!(self, "col-pick"), tr!(self, "col-none"));
        ui.horizontal(|ui| {
            if chrome::icon_button(
                ui,
                "eyedropper-small",
                BAR_ICON,
                self.tool == Tool::Eyedropper,
                true,
                &pick_hint,
            )
            .clicked()
            {
                self.set_tool(Tool::Eyedropper);
            }
            if chrome::icon_button(ui, "no-color", BAR_ICON, false, true, &none_hint).clicked() {
                self.no_color();
            }
        });
    }

    /// The fill's type, Solid, Linear gradient or Radial gradient, as in Animate's Color panel,
    /// and with a gradient its ramp, where a stop is picked, added, moved or taken away.
    fn fill_type_and_ramp(&mut self, ui: &mut Ui) {
        let labels = [
            tr!(self, "col-fill-solid"),
            tr!(self, "opt-linear"),
            tr!(self, "opt-radial"),
        ];
        let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
        let now = match (self.paint.gradient_enabled, self.paint.gradient_radial) {
            (false, _) => 0,
            (true, false) => 1,
            (true, true) => 2,
        };
        if let Some(index) = chrome::segmented_some(ui, &labels, now, &[true, true, true]) {
            self.paint.gradient_enabled = index > 0;
            self.paint.gradient_radial = index == 2;
        }
        if !self.paint.gradient_enabled {
            ui.add_space(4.0);
            return;
        }
        ui.add_space(4.0);
        let hint = tr!(self, "col-ramp-hint");
        let paint = &mut self.paint;
        ramp(
            ui,
            paint.fill,
            &mut paint.gradient_inner,
            paint.gradient_end,
            &mut paint.gradient_pick,
            &hint,
        );
        ui.add_space(2.0);
    }

    /// The colour the picker, the hex field and the swatches set: the stroke's, the fill's, or
    /// with a gradient the stop picked on the ramp.
    fn picked_color_mut(&mut self) -> &mut Color32 {
        let paint = &mut self.paint;
        match self.color_target {
            ColorTarget::Stroke => &mut paint.stroke_color,
            _ if !paint.gradient_enabled => &mut paint.fill,
            _ => match paint.gradient_pick {
                StopPick::Start => &mut paint.fill,
                StopPick::End => &mut paint.gradient_end,
                StopPick::Inner(i) => match paint.gradient_inner.get_mut(i) {
                    Some(stop) => &mut stop.1,
                    None => &mut paint.fill,
                },
            },
        }
    }
}

/// `#RRGGBB` or `RRGGBB` (also three-digit `#RGB`) as an opaque color.
pub(crate) fn parse_hex(text: &str) -> Option<Color32> {
    let digits = text.trim().trim_start_matches('#');
    let expand = |s: &str| u8::from_str_radix(s, 16).ok();
    match digits.len() {
        6 => Some(Color32::from_rgb(
            expand(&digits[0..2])?,
            expand(&digits[2..4])?,
            expand(&digits[4..6])?,
        )),
        3 => {
            let d = |i: usize| expand(&digits[i..=i]).map(|v| v * 17);
            Some(Color32::from_rgb(d(0)?, d(1)?, d(2)?))
        }
        _ => None,
    }
}
