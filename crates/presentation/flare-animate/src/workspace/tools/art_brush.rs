//! The Paint Brush's art and pattern brushes in the window: the Paint Brush's options choose Ink
//! (the line, as before), Art (the artwork stretched along the drag) or Pattern (its instances
//! repeated along it), with a library symbol as the artwork. The drag lays the result as one undo
//! step. The rules are `flare_tools::art_brush`.

use egui::Ui;
use flare_core::SymbolId;
use flare_input::{InputSample, SteadyMode};
use flare_tools::art_brush::{ArtBrush, ArtKind, SPACING_RANGE, lay_art_strokes};
use flare_tools::brush::{BrushMode, Paint, Placement};
use flare_ui::chrome;

use crate::workspace::*;

/// The art brush in hand: Ink (none), Art or Pattern; the artwork's symbol; and a pattern's gap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::workspace) struct ArtChoice {
    pub(in crate::workspace) kind: Option<ArtKind>,
    pub(in crate::workspace) symbol: Option<SymbolId>,
    pub(in crate::workspace) spacing: f32,
}

impl Default for ArtChoice {
    fn default() -> Self {
        Self {
            kind: None,
            symbol: None,
            spacing: 1.0,
        }
    }
}

impl Workspace {
    /// The art brush's choice in the Paint Brush's options: Ink, Art or Pattern, the artwork and a
    /// pattern's gap.
    pub(in crate::workspace) fn art_brush_options(&mut self, ui: &mut Ui) {
        let kinds = [
            (None, tr!(self, "art-brush-ink")),
            (Some(ArtKind::Stretched), tr!(self, "art-brush-art")),
            (Some(ArtKind::Pattern), tr!(self, "art-brush-pattern")),
        ];
        let current = self.paint.art.kind;
        ui.horizontal(|ui| {
            for (kind, label) in kinds {
                if ui.selectable_label(current == kind, label).clicked() {
                    self.paint.art.kind = kind;
                }
            }
        });
        if self.paint.art.kind.is_none() {
            return;
        }
        let symbols: Vec<(SymbolId, String)> = self
            .document()
            .symbols()
            .iter()
            .map(|s| (s.id(), s.name().to_owned()))
            .collect();
        let selected = self
            .paint
            .art
            .symbol
            .and_then(|id| symbols.iter().find(|(s, _)| *s == id))
            .map(|(_, name)| name.clone())
            .unwrap_or_else(|| tr!(self, "art-brush-none"));
        let label = tr!(self, "art-brush-artwork");
        ui.horizontal(|ui| {
            ui.label(label);
            egui::ComboBox::from_id_salt("art-brush-artwork")
                .selected_text(selected)
                .show_ui(ui, |ui| {
                    for (id, name) in &symbols {
                        if ui
                            .selectable_label(self.paint.art.symbol == Some(*id), name)
                            .clicked()
                        {
                            self.paint.art.symbol = Some(*id);
                        }
                    }
                });
        });
        if self.paint.art.kind == Some(ArtKind::Pattern) {
            let mut spacing = self.paint.art.spacing;
            let label = tr!(self, "art-brush-spacing");
            let range = *SPACING_RANGE.start() as f32..=*SPACING_RANGE.end() as f32;
            chrome::slider(ui, &label, &mut spacing, range, "", false);
            self.paint.art.spacing = spacing;
        }
    }

    /// Lays the drag `strokes` as the art brush: the artwork stretched or repeated along each line,
    /// as one undo step. With no artwork chosen, or a refusal, the message says why and nothing
    /// changes.
    pub(in crate::workspace) fn draw_art_strokes(
        &mut self,
        strokes: Vec<Vec<InputSample>>,
        tolerance: f64,
    ) {
        let (Some(kind), Some(symbol)) = (self.paint.art.kind, self.paint.art.symbol) else {
            let message = tr!(self, "art-brush-none-chosen");
            return self.report(message);
        };
        let Some(scene) = self.scene_id() else {
            let message = tr!(self, "tools-no-scene");
            return self.report(message);
        };
        let Some(art) = ArtBrush::new(
            kind,
            symbol,
            self.paint_brush.size,
            f64::from(self.paint.art.spacing),
        ) else {
            return;
        };
        // The Paint Brush's Ink line is laid from the pointer's own samples, with no steadying or
        // ruler; the art brushes lay the line the same way, so the artwork follows the same hand.
        let c = self.paint.stroke_color.to_array();
        let paint = Paint {
            color: flare_core::Rgba8::new(c[0], c[1], c[2], c[3]),
            flow: 1.0,
            stabilizer: 0,
            tolerance,
            steady: SteadyMode::Off,
            string_length: f64::from(self.paint.steady.string_length),
            guide: Default::default(),
            mode: BrushMode::Normal,
        };
        let placement = Placement {
            scene,
            target: self.drawing_target(),
            frame: self.frame,
            duration: None,
            merge: !self.paint.object_drawing,
        };
        match lay_art_strokes(
            self.document(),
            placement,
            &self.paint_brush.stroke(),
            paint,
            &strokes,
            &art,
        ) {
            Ok(plan) => {
                let label = tr!(self, "msg-art-brush");
                match self.active_mut().apply_labeled(plan.draw.commands, &label) {
                    Ok(()) => {
                        self.status = None;
                        self.current_layer = Some(plan.draw.layer);
                    }
                    Err(error) => {
                        let message =
                            tr!(self, "tools-draw-error", &[("error", &error.to_string())]);
                        self.report(message);
                    }
                }
            }
            Err(error) => {
                let message = tr!(self, "art-brush-refused", &[("error", &error.to_string())]);
                self.report(message);
            }
        }
    }
}
