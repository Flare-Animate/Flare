//! The Eraser in the workspace: dragging rubs out what the eraser passes over as it goes, on the
//! layer chosen in the timeline (every layer a drawing tool may change when none is), as one undo
//! step; a click rubs out a dot. With Faucet on, a click deletes the whole shape under it instead,
//! as the Eraser always did before it could rub.
//! A straightened drag (Straight, or Shift held as it starts) cannot be known until it ends, so it
//! shows the area it will rub and rubs it out on release.

use egui::{Color32, Pos2, Ui};
use flare_core::LayerId;
use flare_input::InputSample;
use flare_tools::eraser::{
    EraseMode, MAX_ERASER_SIZE, Rub, TipShape, erase_mode, eraser_sides, tip_outlines,
};
use flare_ui::chrome;

use super::stroke_preview::{PreviewSides, PreviewStroke};
use crate::workspace::selection::step_label;
use crate::workspace::*;

/// What the area an eraser drag covers is shown in while dragging: see-through, so what will be
/// rubbed out still shows under it.
const ERASER_INK: Color32 = Color32::from_rgba_premultiplied(70, 90, 140, 110);

/// How far a drag that rubs out as it goes has got.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::workspace) struct LiveErase {
    /// How many samples of the drag have been rubbed out along.
    done: usize,
    /// The sample the rubbing has reached; the next stretch starts here, so the stretches meet.
    reached: Option<InputSample>,
    /// The revision the drag's own last change left the document at, to add the next to it.
    step: Option<u64>,
}

impl Workspace {
    /// The layer the Eraser keeps to: the one chosen in the timeline (by clicking it or one of its
    /// frames, or by drawing on it), so what is on the other layers is safe. With none chosen, or
    /// one since deleted, it reaches every layer, as Animate's does.
    pub(in crate::workspace) fn eraser_layer(&self) -> Option<LayerId> {
        self.current_layer.filter(|id| self.layer(*id).is_some())
    }

    /// Whether the Eraser reaches the layer `span` is on: see [`eraser_layer`](Self::eraser_layer).
    fn eraser_reaches(&self, span: SpanRef) -> bool {
        let Some(scene) = self.document().scenes().first() else {
            return false;
        };
        let layers = scene.timeline().layers();
        layers
            .iter()
            .position(|l| l.id() == span.layer)
            .is_some_and(|index| flare_tools::eraser::reaches(layers, index, self.eraser_layer()))
    }

    /// What a Faucet click at `point` deletes: the shape under it on a layer the Eraser reaches,
    /// looking past shapes on the other layers drawn over it.
    pub(in crate::workspace) fn faucet_hit(&self, point: Pos2) -> Option<SpanRef> {
        self.glyph_hit_where(point, |span| {
            self.on_unlocked_layer(span) && self.eraser_reaches(span)
        })
        .or_else(|| {
            self.text_box_hit(point)
                .filter(|span| self.eraser_reaches(*span))
        })
    }

    /// Whether the eraser in hand works along a drag with its round tip: the Eraser rubbing out
    /// shapes (rather than deleting whole shapes, or rubbing out pixels on a raster layer, which
    /// `blend_kind` takes), or a vector eraser of a type that uses the tip.
    pub(in crate::workspace) fn eraser_rubs(&self) -> bool {
        if self.tool != Tool::Eraser {
            return false;
        }
        match self.vector_eraser() {
            Some(kind) => kind.uses_tip(),
            None => !self.eraser_faucet && !self.on_raster_layer(),
        }
    }

    /// Rubs out the stretch of the drag in progress since the last frame, and its mirror images,
    /// as part of the drag's one undo step. Each frame cuts only that short stretch, so the cost
    /// stays the same however long the drag gets. A drag that starts straightened waits for
    /// release instead.
    pub(in crate::workspace) fn erase_as_dragged(&mut self) {
        if !self.eraser_rubs() {
            return;
        }
        if self.freehand.len() == 1 && self.live_erase.is_none() {
            if self.paint.straight_edge || self.paint.straight_held {
                return;
            }
            self.live_erase = Some(LiveErase::default());
            self.eraser_start = self.freehand.first().map(|s| glamx::DVec2::new(s.x, s.y));
        }
        let samples = std::mem::take(&mut self.freehand);
        self.erase_new(&samples);
        self.freehand = samples;
    }

    /// Rubs out the part of the drag through `samples` that has not been rubbed out yet.
    fn erase_new(&mut self, samples: &[InputSample]) {
        let Some(mut live) = self.live_erase else {
            return;
        };
        let Some(&last) = samples.last() else {
            return;
        };
        if live.reached == Some(last) {
            return;
        }
        let from = live.done.min(samples.len() - 1);
        let stretch: Vec<InputSample> = live
            .reached
            .into_iter()
            .chain(samples[from..].iter().copied())
            .collect();
        live.done = samples.len();
        live.reached = Some(last);
        live.step = self.erase_joining(stretch, live.step);
        self.live_erase = Some(live);
    }

    /// Ends a drag that rubs out as it goes, rubbing out what is left of it; a drag that waited
    /// for release rubs out all of `samples` now. The stroke has already been taken off the
    /// workspace by then, so what is left is found in `samples`.
    pub(in crate::workspace) fn finish_erase(&mut self, samples: Vec<InputSample>) {
        if self.live_erase.is_some() {
            self.erase_new(&samples);
            self.live_erase = None;
            return;
        }
        self.eraser_start = samples.first().map(|s| glamx::DVec2::new(s.x, s.y));
        self.erase_joining(samples, None);
    }

    /// Takes back what a drag that was rubbing out as it went has rubbed out, when the drag is
    /// cancelled, as a cancelled Brush stroke leaves nothing.
    pub(in crate::workspace) fn cancel_erase(&mut self) {
        let Some(live) = self.live_erase.take() else {
            return;
        };
        if live.step == Some(self.active().revision()) {
            self.active_mut().undo();
        }
    }

    /// Rubs out what `samples` (and its mirror images) passed over, joining the undo step the
    /// revision `joining` names when it is still the newest. Gives the revision to join next.
    fn erase_joining(&mut self, samples: Vec<InputSample>, joining: Option<u64>) -> Option<u64> {
        let size = f64::from(self.eraser_size);
        let outlines: Vec<_> = self
            .stroke_set(samples)
            .iter()
            .flat_map(|stroke| tip_outlines(self.eraser_tip, stroke, size, self.eraser_pressure))
            .filter(|outline| outline.len() >= 3)
            .collect();
        let scene = self.scene_id()?;
        let selected = self.selected_shape_ids();
        let commands = if let Some(kind) = self.vector_eraser() {
            flare_tools::eraser::vector::erase_with(
                self.document(),
                scene,
                self.frame,
                &outlines,
                kind.take(),
                self.eraser_layer(),
                &selected,
            )
        } else {
            erase_mode(
                self.document(),
                scene,
                self.frame,
                &outlines,
                self.eraser_mode,
                Rub {
                    only: self.eraser_layer(),
                    selected: &selected,
                    start: self.eraser_start,
                },
            )
        };
        if commands.is_empty() {
            return joining;
        }
        let label = step_label(&self.tr("msg-erase"));
        match self.active_mut().apply_joining(commands, &label, joining) {
            Ok(Some(revision)) => {
                self.status = None;
                Some(revision)
            }
            Ok(None) => joining,
            Err(error) => {
                self.report(format!("Cannot {}: {error}", self.tr("msg-erase")));
                joining
            }
        }
    }

    /// The ids of the shapes selected, which Erase Selected Fills works on.
    pub(in crate::workspace) fn selected_shape_ids(&self) -> Vec<flare_core::ShapeId> {
        let Some(scene) = self.scene_id() else {
            return Vec::new();
        };
        self.selected
            .iter()
            .chain(&self.also_selected)
            .filter_map(|at| {
                flare_tools::ops::find_span(self.document(), scene, *at)?.element(at.element)
            })
            .filter_map(|content| match content {
                flare_document::Content::Shape(shape) => Some(shape.id()),
                _ => None,
            })
            .collect()
    }

    /// Rubs out a dot the size of the eraser at `point`.
    pub(in crate::workspace) fn erase_dot(&mut self, point: Pos2) {
        let Some(at) = InputSample::mouse(f64::from(point.x), f64::from(point.y)) else {
            return;
        };
        self.live_erase = None;
        self.eraser_start = Some(glamx::DVec2::new(at.x, at.y));
        self.erase_joining(vec![at], None);
    }

    /// The area an eraser drag through `strokes` covers, to show while dragging. A drag that
    /// rubs out as it goes shows nothing: what it has rubbed out is already gone.
    pub(in crate::workspace) fn eraser_previews(
        &self,
        strokes: &[Vec<InputSample>],
    ) -> Vec<PreviewStroke> {
        if self.live_erase.is_some() {
            return Vec::new();
        }
        let size = f64::from(self.eraser_size);
        strokes
            .iter()
            .flat_map(|stroke| self.eraser_preview_of(stroke, size))
            .collect()
    }

    /// The shown area of one drag: the round tip's sides, or the square tip's hexagons, each
    /// filled, so what is shown is what [`erase_joining`](Self::erase_joining) cuts.
    fn eraser_preview_of(&self, stroke: &[InputSample], size: f64) -> Vec<PreviewStroke> {
        match self.eraser_tip {
            TipShape::Round => eraser_sides(stroke, size, self.eraser_pressure)
                .map(|sides| PreviewStroke {
                    points: Vec::new(),
                    halves: Vec::new(),
                    color: ERASER_INK,
                    sides: Some(PreviewSides::of(&sides)),
                    area: Vec::new(),
                })
                .into_iter()
                .collect(),
            TipShape::Square => tip_outlines(TipShape::Square, stroke, size, self.eraser_pressure)
                .into_iter()
                .filter(|outline| outline.len() >= 3)
                .map(|outline| PreviewStroke {
                    points: Vec::new(),
                    halves: Vec::new(),
                    color: ERASER_INK,
                    sides: None,
                    area: outline
                        .iter()
                        .map(|p| Pos2::new(p.x as f32, p.y as f32))
                        .collect(),
                })
                .collect(),
        }
    }

    /// The Eraser's options: which eraser it is, then for the one that rubs out its size, whether
    /// pen pressure sets it, and Faucet; a vector eraser has its own.
    pub(in crate::workspace) fn eraser_options(&mut self, ui: &mut Ui) {
        self.eraser_picker(ui);
        if let Some(kind) = self.vector_eraser() {
            return self.vector_eraser_options(ui, kind);
        }
        if self.blend_kind().is_some() {
            self.blend_options(ui);
            return self.steady_options(ui);
        }
        self.eraser_tip_options(ui);
        self.eraser_mode_options(ui);
        let (faucet, tip) = (tr!(self, "opt-faucet"), tr!(self, "opt-faucet-tip"));
        chrome::row(ui, &faucet, |ui| {
            ui.checkbox(&mut self.eraser_faucet, "").on_hover_text(&tip);
        });
        if self.steadies() {
            self.steady_options(ui);
        }
        ui.weak(if self.eraser_faucet {
            tr!(self, "tools-help-eraser-faucet")
        } else {
            tr!(self, "tools-help-eraser")
        });
    }

    /// The round tip's Size and whether pen pressure sets it, which the rubbing Eraser and the
    /// vector erasers that use a tip share.
    pub(in crate::workspace) fn eraser_tip_options(&mut self, ui: &mut Ui) {
        let size = tr!(self, "opt-size");
        chrome::slider(
            ui,
            &size,
            &mut self.eraser_size,
            1.0..=MAX_ERASER_SIZE as f32,
            " px",
            true,
        );
        let (pressure, tip) = (
            tr!(self, "opt-pressure-size"),
            tr!(self, "opt-pressure-size-tip"),
        );
        chrome::row(ui, &pressure, |ui| {
            ui.checkbox(&mut self.eraser_pressure, "")
                .on_hover_text(&tip);
        });
    }
}

impl Workspace {
    /// Animate's Eraser Mode list and the tip's shape.
    fn eraser_mode_options(&mut self, ui: &mut Ui) {
        let name = |ws: &Self, mode: EraseMode| match mode {
            EraseMode::Normal => tr!(ws, "opt-erase-normal"),
            EraseMode::Fills => tr!(ws, "opt-erase-fills"),
            EraseMode::Lines => tr!(ws, "opt-erase-lines"),
            EraseMode::SelectedFills => tr!(ws, "opt-erase-selected"),
            EraseMode::Inside => tr!(ws, "opt-erase-inside"),
        };
        let shown = name(self, self.eraser_mode);
        let names: Vec<(EraseMode, String)> = EraseMode::ALL
            .into_iter()
            .map(|m| (m, name(self, m)))
            .collect();
        let mut pick = None;
        chrome::row(ui, &tr!(self, "opt-erase-mode"), |ui| {
            egui::ComboBox::from_id_salt("eraser-mode")
                .selected_text(shown)
                .width(ui.available_width().min(200.0))
                .truncate()
                .show_ui(ui, |ui| {
                    for (mode, label) in &names {
                        if ui
                            .selectable_label(*mode == self.eraser_mode, label)
                            .clicked()
                        {
                            pick = Some(*mode);
                        }
                    }
                });
        });
        if let Some(mode) = pick {
            self.eraser_mode = mode;
        }
        let (square, tip) = (
            tr!(self, "opt-erase-square"),
            tr!(self, "opt-erase-square-tip"),
        );
        let mut is_square = self.eraser_tip == TipShape::Square;
        chrome::row(ui, &square, |ui| {
            ui.checkbox(&mut is_square, "").on_hover_text(&tip);
        });
        self.eraser_tip = if is_square {
            TipShape::Square
        } else {
            TipShape::Round
        };
    }
}
