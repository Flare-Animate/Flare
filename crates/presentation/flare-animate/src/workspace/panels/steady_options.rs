//! The stroke steadying and the ruler the Pencil, the Brush and the rubbing Eraser share: how the
//! hand is steadied (a moving average, one that catches up, or a pulled string) and which ruler
//! guides it, with its settings and Place, which drags its points on the stage.

use egui::Ui;
use flare_input::SteadyMode;
use flare_tools::guide::{GuideKind, MAX_VANISHING_POINTS, MIN_RATIO};
use flare_ui::chrome;

use crate::workspace::Workspace;

fn steady_key(mode: SteadyMode) -> &'static str {
    match mode {
        SteadyMode::Off => "opt-steady-off",
        SteadyMode::Average => "opt-steady-average",
        SteadyMode::CatchUp => "opt-steady-catch-up",
        SteadyMode::String => "opt-steady-string",
    }
}

fn guide_key(kind: GuideKind) -> &'static str {
    match kind {
        GuideKind::Off => "opt-guide-off",
        GuideKind::Parallel => "opt-guide-parallel",
        GuideKind::Perspective => "opt-guide-perspective",
        GuideKind::Ellipse => "opt-guide-ellipse",
    }
}

impl Workspace {
    pub(in crate::workspace) fn steady_options(&mut self, ui: &mut Ui) {
        let mut mode = self.paint.steady.mode;
        let names = SteadyMode::ALL.map(|m| self.tr(steady_key(m)));
        let (label, tip) = (tr!(self, "opt-steady"), tr!(self, "opt-steady-tip"));
        chrome::row(ui, &label, |ui| {
            egui::ComboBox::from_id_salt("steady_mode")
                .selected_text(self.tr(steady_key(mode)))
                .show_ui(ui, |ui| {
                    for (m, name) in SteadyMode::ALL.into_iter().zip(&names) {
                        ui.selectable_value(&mut mode, m, name);
                    }
                })
                .response
                .on_hover_text(tip);
        });
        self.paint.steady.mode = mode;
        match mode {
            SteadyMode::Off => {}
            SteadyMode::Average | SteadyMode::CatchUp => {
                let mut level = self.steady_level();
                let (label, tip) = (
                    tr!(self, "opt-stabilization"),
                    tr!(self, "opt-stabilization-tip"),
                );
                let max = flare_input::MAX_STABILIZER_LEVEL;
                chrome::slider(ui, &label, &mut level, 0..=max, "", false).on_hover_text(tip);
                if self.tool == crate::workspace::Tool::Brush {
                    self.brush_shelf.set_stabilizer(level);
                } else {
                    self.paint.steady.level = level.min(max);
                }
            }
            SteadyMode::String => {
                let (label, tip) = (
                    tr!(self, "opt-string-length"),
                    tr!(self, "opt-string-length-tip"),
                );
                let max = flare_input::MAX_STRING_LENGTH as f32;
                let length = &mut self.paint.steady.string_length;
                chrome::slider(ui, &label, length, 1.0..=max, " px", true).on_hover_text(tip);
                *length = length.clamp(1.0, max);
            }
        }
        self.guide_options(ui);
    }

    fn guide_options(&mut self, ui: &mut Ui) {
        let mut kind = self.paint.steady.guide.kind;
        let names = GuideKind::ALL.map(|k| self.tr(guide_key(k)));
        let (label, tip) = (tr!(self, "opt-guide"), tr!(self, "opt-guide-tip"));
        chrome::row(ui, &label, |ui| {
            egui::ComboBox::from_id_salt("ruler_kind")
                .selected_text(self.tr(guide_key(kind)))
                .show_ui(ui, |ui| {
                    for (k, name) in GuideKind::ALL.into_iter().zip(&names) {
                        ui.selectable_value(&mut kind, k, name);
                    }
                })
                .response
                .on_hover_text(tip);
        });
        if kind != self.paint.steady.guide.kind {
            self.set_guide_kind(kind);
        }
        let guide = &mut self.paint.steady.guide;
        match kind {
            GuideKind::Off => return,
            GuideKind::Parallel | GuideKind::Ellipse => {
                let label = tr!(self, "opt-angle");
                let guide = &mut self.paint.steady.guide;
                chrome::row(ui, &label, |ui| {
                    flare_ui::fields::angle_field(ui, &mut guide.angle, -180.0..=180.0);
                });
            }
            GuideKind::Perspective => {
                let mut count = guide.vanishing.clamp(1, MAX_VANISHING_POINTS);
                let label = tr!(self, "opt-guide-points");
                chrome::slider(ui, &label, &mut count, 1..=MAX_VANISHING_POINTS, "", false);
                self.paint.steady.guide.vanishing = count;
            }
        }
        if kind == GuideKind::Ellipse {
            let label = tr!(self, "opt-guide-ratio");
            let mut percent = self.paint.steady.guide.ratio * 100.0;
            chrome::slider(
                ui,
                &label,
                &mut percent,
                MIN_RATIO * 100.0..=100.0,
                " %",
                false,
            );
            self.paint.steady.guide.ratio = (percent / 100.0).clamp(MIN_RATIO, 1.0);
        }
        if !self.paint.steady.guide.handles().is_empty() {
            let (place, tip) = (
                tr!(self, "opt-guide-place"),
                tr!(self, "opt-guide-place-tip"),
            );
            let placing = &mut self.paint.steady.placing;
            chrome::row(ui, "", |ui| {
                ui.toggle_value(placing, place).on_hover_text(tip);
            });
        }
    }
}
