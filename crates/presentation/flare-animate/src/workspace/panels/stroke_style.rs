//! The stroke style a line is being drawn in (Straight, Smooth, Ink or Brush), shown as a badge
//! in the tool options, the status bar and beside the pointer, and the Pencil's and the Brush's
//! mode switches.

use crate::workspace::{Tool, Workspace};
use egui::Ui;
use flare_tools::brush::BrushMode;
use flare_tools::stroke_mode::{PencilMode, StrokeStyle};
use flare_ui::{chrome, icons, theme};

impl Workspace {
    /// How the line of the tool in hand comes out, or `None` for a tool that draws no line.
    /// The Line tool is straight; the Pencil follows its mode; the Brush is a brush. Straight
    /// (the option, or Shift held) makes the Pencil and the Brush draw a straight line, so the
    /// badge turns Straight the moment Shift goes down.
    pub(in crate::workspace) fn stroke_style(&self) -> Option<StrokeStyle> {
        let straightened = self.paint.straight_edge || self.paint.straight_held;
        match self.tool {
            Tool::Line => Some(StrokeStyle::Straight),
            Tool::Pencil if straightened => Some(StrokeStyle::Straight),
            Tool::Pencil => Some(self.paint.pencil_mode.style()),
            Tool::Brush if self.blend_kind().is_some() => None,
            Tool::Brush if straightened => Some(StrokeStyle::Straight),
            Tool::Brush => Some(StrokeStyle::Brush),
            _ => None,
        }
    }

    /// The translated name of a stroke style.
    pub(in crate::workspace) fn stroke_style_label(&self, style: StrokeStyle) -> String {
        self.tr(style.label_key())
    }

    /// In the tool options: the Pencil's three modes, and the badge naming the style in use.
    pub(super) fn stroke_style_options(&mut self, ui: &mut Ui) {
        let Some(style) = self.stroke_style() else {
            return;
        };
        if self.tool == Tool::Pencil {
            let labels: Vec<String> = PencilMode::ALL
                .iter()
                .map(|m| self.tr(&format!("pencil-mode-{}", m.name())))
                .collect();
            let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
            let at = PencilMode::ALL
                .iter()
                .position(|m| *m == self.paint.pencil_mode)
                .unwrap_or(1);
            chrome::row(ui, &tr!(self, "opt-pencil-mode"), |_| {});
            if let Some(chosen) = chrome::segmented(ui, &refs, at) {
                self.paint.pencil_mode = PencilMode::ALL[chosen];
            }
        }
        if self.tool == Tool::Brush {
            self.brush_mode_options(ui);
        }
        let label = self.stroke_style_label(style);
        ui.horizontal(|ui| {
            ui.add(icons::image(style.icon(), 16.0, theme::accent()));
            ui.label(label);
        })
        .response
        .on_hover_text(tr!(self, "line-style-hint"));
    }

    /// In the Brush's options: Normal, Behind or Inside.
    fn brush_mode_options(&mut self, ui: &mut Ui) {
        let labels: Vec<String> = BrushMode::ALL
            .iter()
            .map(|m| self.tr(&format!("brush-mode-{}", m.key())))
            .collect();
        let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        let at = BrushMode::ALL
            .iter()
            .position(|m| *m == self.paint.brush_mode)
            .unwrap_or(0);
        let tip = tr!(self, "brush-mode-tip");
        chrome::row(ui, &tr!(self, "opt-brush-mode"), |ui| {
            ui.weak("?").on_hover_text(tip);
        });
        if let Some(chosen) = chrome::segmented(ui, &refs, at) {
            self.paint.brush_mode = BrushMode::ALL[chosen];
        }
    }
}
