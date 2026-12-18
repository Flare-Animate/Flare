//! Putting drawn shapes into the active layer, as Animate keeps everything drawn on a layer.

use flare_document::Shape;
use flare_tools::brush::BrushMode;
use flare_tools::ops::{self, DrawRefusal, Target};
use glamx::DVec2;

use super::*;

impl Workspace {
    /// Adds `shape` to the active layer's keyframe at the playhead, as one undo step.
    pub(super) fn draw_shape(&mut self, shape: Shape, name: &str) {
        self.draw_shapes(vec![shape], name);
    }

    /// Adds every shape to the active layer's keyframe at the playhead, in order and on top of
    /// what is there, as one undo step (`flare_tools::ops::draw_shapes` decides where they go).
    /// A layer that is locked, hidden, a folder, mask, guide or camera, and a keyframe that
    /// cannot hold several elements, is refused with a message saying why.
    pub(super) fn draw_shapes(&mut self, shapes: Vec<Shape>, name: &str) {
        let shapes = self.in_drawing_mode(shapes);
        self.place_drawn(shapes, name, Placing::Over);
    }

    /// Brush strokes, each with the point where it started, laid in the Brush's mode
    /// (`flare_tools::brush::draw_in_mode`), as one undo step. A mode that leaves nothing of
    /// them to paint says so and changes nothing.
    pub(super) fn draw_brush_strokes(&mut self, strokes: Vec<(Shape, DVec2)>, name: &str) {
        let (shapes, starts): (Vec<Shape>, Vec<DVec2>) = strokes.into_iter().unzip();
        let shapes = self.in_drawing_mode(shapes);
        let mode = self.paint.brush_mode;
        self.place_drawn(shapes, name, Placing::InMode(mode, starts));
    }

    /// Adds an area the Paint Bucket filled to the active layer's keyframe at the playhead, under
    /// everything there so the lines around it still show whole, as one undo step.
    pub(super) fn draw_shape_under(&mut self, shape: Shape) {
        let name = self.tr("tools-layer-fill");
        self.place_drawn(vec![shape], &name, Placing::Under);
    }

    fn place_drawn(&mut self, shapes: Vec<Shape>, name: &str, how: Placing) {
        if shapes.is_empty() {
            return;
        }
        let Some(scene) = self.scene_id() else {
            let message = tr!(self, "tools-no-scene");
            self.report(message);
            return;
        };
        // German nouns keep their capital letter inside a sentence; the other languages that have
        // capitals write a common noun in lower case.
        let noun = if self.language() == flare_i18n::Language::German {
            name.to_owned()
        } else {
            name.to_lowercase()
        };
        let draw_label = tr!(self, "tools-draw-label", &[("name", &noun)]);
        let target = self.drawing_target();
        let new_layer = tr!(self, "name-new-layer", &[("n", "1")]);
        let plan = match (how, shapes.as_slice()) {
            (Placing::Under, [shape]) => flare_tools::paint::pour_under(
                self.document(),
                scene,
                target,
                self.frame,
                shape.clone(),
                &new_layer,
            ),
            (Placing::InMode(mode, starts), _) => {
                let strokes = shapes.into_iter().zip(starts).collect();
                match flare_tools::brush::draw_in_mode(
                    self.document(),
                    scene,
                    target,
                    self.frame,
                    None,
                    strokes,
                    mode,
                    &new_layer,
                ) {
                    Ok(Some(plan)) => Ok(plan),
                    Ok(None) => {
                        let message = tr!(self, "msg-brush-mode-nothing");
                        self.report(message);
                        return;
                    }
                    Err(refusal) => Err(refusal),
                }
            }
            _ => ops::draw_shapes(
                self.document(),
                scene,
                target,
                self.frame,
                None,
                shapes,
                &new_layer,
            ),
        };
        let plan = match plan {
            Ok(plan) => plan,
            Err(refusal) => {
                let message = self.drawing_refusal(&refusal);
                self.report(message);
                return;
            }
        };
        match self.active_mut().apply_labeled(plan.commands, &draw_label) {
            Ok(()) => {
                self.status = None;
                self.current_layer = Some(plan.layer);
            }
            Err(error) => {
                let message = tr!(self, "tools-draw-error", &[("error", &error.to_string())]);
                self.report(message);
            }
        }
    }

    /// The layer a drawing goes on: the one chosen in the timeline; with none chosen (or a
    /// deleted one) the topmost that can take art.
    pub(super) fn drawing_target(&self) -> Target {
        self.current_layer
            .filter(|id| self.layer(*id).is_some())
            .map_or(Target::Default, Target::Layer)
    }

    /// What `refusal` is said as, naming the active layer.
    pub(super) fn drawing_refusal(&self, refusal: &DrawRefusal) -> String {
        let name = self
            .active_layer()
            .map(|l| l.name().to_owned())
            .unwrap_or_default();
        let args = [("name", name.as_str())];
        match refusal {
            DrawRefusal::Locked => tr!(self, "tools-draw-locked", &args),
            DrawRefusal::Hidden => tr!(self, "tools-draw-hidden", &args),
            DrawRefusal::Held | DrawRefusal::TooMany => tr!(self, "tools-draw-held", &args),
            DrawRefusal::NotArt | DrawRefusal::NoSuchLayer | DrawRefusal::NoSuchScene => {
                tr!(self, "tools-draw-not-art", &args)
            }
        }
    }
}

/// Where drawn shapes go in the keyframe.
enum Placing {
    /// On top of everything, as every drawing tool draws.
    Over,
    /// Under everything, as the Paint Bucket pours on the empty stage.
    Under,
    /// As the Brush's mode lays them, each stroke with the point where it started.
    InMode(BrushMode, Vec<DVec2>),
}
