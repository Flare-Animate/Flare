//! Steadying and guiding a freehand stroke while it is drawn: the stabilizer's modes
//! (`flare_input::Steady`), the rulers that guide the hand (`flare_tools::guide`), and their
//! marks on the stage: the string the line is pulled on, the track a ruler gives through the
//! pointer, and the ruler's points, which are dragged while Place is on.

use egui::{Color32, Painter, Pos2, Response, Stroke};
use flare_input::{InputSample, Steady, SteadyMode};
use flare_tools::guide::{Guide, GuideKind, Guided};
use glamx::DVec2;

use crate::workspace::*;
use flare_tools::blend::BlendKind;

/// The string and the circle at the pen, as Lazy Nezumi and Krita's rope draw them.
const STRING_INK: Color32 = Color32::from_rgb(80, 220, 230);
/// The tracks a ruler gives, faint enough to draw over.
const GUIDE_INK: Color32 = Color32::from_rgba_premultiplied(70, 140, 160, 150);
/// The ruler's points.
const HANDLE_INK: Color32 = Color32::from_rgb(255, 170, 60);
/// How far from a ruler's point, in screen points, a press takes it while placing.
const HANDLE_REACH: f32 = 14.0;
/// The radius of a ruler's point on screen.
const HANDLE_RADIUS: f32 = 6.0;

/// The stroke steadying of the Pencil and the rubbing Eraser, the Brush's own level aside, and
/// the ruler that guides all three.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::workspace) struct SteadySettings {
    pub(in crate::workspace) mode: SteadyMode,
    /// Samples the Pencil and the Eraser average; the Brush keeps its level with its brush.
    pub(in crate::workspace) level: u8,
    /// The string's length in screen pixels.
    pub(in crate::workspace) string_length: f32,
    pub(in crate::workspace) guide: Guide,
    /// Whether the ruler's points have been put on this stage yet.
    pub(in crate::workspace) guide_placed: bool,
    /// Drags on the stage move the ruler's points instead of drawing.
    pub(in crate::workspace) placing: bool,
    /// The ruler point being dragged.
    pub(in crate::workspace) dragging: Option<usize>,
}

impl Default for SteadySettings {
    fn default() -> Self {
        Self {
            mode: SteadyMode::Average,
            level: 0,
            string_length: 40.0,
            guide: Guide::default(),
            guide_placed: false,
            placing: false,
            dragging: None,
        }
    }
}

/// The steadying and the ruler of the stroke being drawn.
#[derive(Clone, Debug)]
pub(in crate::workspace) struct SteadyStroke {
    steady: Steady,
    guided: Guided,
}

impl Workspace {
    /// Whether the tool in hand draws a freehand line that is steadied and guided: the Pencil,
    /// the Brush and the rubbing Eraser, on a drawing or a raster layer.
    pub(in crate::workspace) fn steadies(&self) -> bool {
        match self.tool {
            Tool::Pencil | Tool::PaintBrush | Tool::Brush => true,
            Tool::Eraser => self.eraser_rubs() || self.blend_kind() == Some(BlendKind::Erase),
            _ => false,
        }
    }

    /// The samples the tool in hand averages: the Brush's own, or the shared level.
    pub(in crate::workspace) fn steady_level(&self) -> u8 {
        if self.tool == Tool::Brush {
            self.brush_shelf.stabilizer()
        } else {
            self.paint.steady.level
        }
    }

    /// `sample` steadied and put on the ruler's track, or `None` when the line does not move for
    /// it. A stroke starts both afresh.
    pub(in crate::workspace) fn steady_freehand(
        &mut self,
        sample: InputSample,
        scale: f32,
    ) -> Option<InputSample> {
        if !self.steadies() {
            self.steady_stroke = None;
            return Some(sample);
        }
        if self.freehand.is_empty() {
            self.steady_stroke = None;
        }
        let settings = self.paint.steady;
        let level = self.steady_level();
        let stroke = self.steady_stroke.get_or_insert_with(|| SteadyStroke {
            steady: Steady::new(
                settings.mode,
                level,
                f64::from(settings.string_length),
                f64::from(scale),
            ),
            guided: Guided::new(settings.guide, f64::from(scale)),
        });
        let steadied = stroke.steady.push(sample)?;
        stroke.guided.push(steadied)
    }

    /// Lays `sample` on the stroke being drawn, and rubs or paints as far as it goes.
    pub(in crate::workspace) fn lay_freehand(&mut self, sample: InputSample, scale: f32) {
        self.push_freehand(sample, scale);
        self.erase_as_dragged();
        self.blend_as_dragged();
    }

    /// `seconds` have passed with the pen down: a catching-up line moves on towards a pen that
    /// has stopped. Says whether it still has a way to go, so the stage keeps drawing.
    pub(in crate::workspace) fn tick_freehand(&mut self, seconds: f32, scale: f32) -> bool {
        let Some(stroke) = self.steady_stroke.as_mut() else {
            return false;
        };
        let samples: Vec<InputSample> = stroke
            .steady
            .tick(f64::from(seconds))
            .into_iter()
            .filter_map(|s| stroke.guided.push(s))
            .collect();
        let more = stroke.steady.catching_up();
        for sample in samples {
            self.lay_freehand(sample, scale);
        }
        more
    }

    /// Ends a steadied stroke where its mode ends it: an average at the pen, a string where the
    /// line is.
    pub(in crate::workspace) fn catch_up_freehand(&mut self, scale: f32) {
        if let Some(mut stroke) = self.steady_stroke.take() {
            for sample in stroke.steady.finish() {
                if let Some(sample) = stroke.guided.push(sample) {
                    self.push_freehand(sample, scale);
                }
            }
        }
    }

    /// Turns a ruler on or off, putting its points on the stage the first time.
    pub(in crate::workspace) fn set_guide_kind(&mut self, kind: GuideKind) {
        let extent = self.stage_extent();
        let settings = &mut self.paint.steady;
        if kind != GuideKind::Off && !settings.guide_placed {
            let placed = Guide::placed_on(DVec2::new(f64::from(extent.x), f64::from(extent.y)));
            let keep = settings.guide;
            settings.guide = Guide {
                points: placed.points,
                ..keep
            };
            settings.guide_placed = true;
        }
        settings.guide.kind = kind;
        if kind == GuideKind::Off || settings.guide.handles().is_empty() {
            settings.placing = false;
        }
    }

    /// While Place is on, a drag on the stage moves the ruler point it starts on, or the nearest
    /// one. Says whether the stage was taken for it, so nothing is drawn.
    pub(in crate::workspace) fn guide_stage(
        &mut self,
        ui: &egui::Ui,
        response: &Response,
        to_doc: impl Fn(Pos2) -> Pos2,
        scale: f32,
    ) -> bool {
        let steadies = self.steadies();
        let settings = &mut self.paint.steady;
        if !(settings.placing && steadies) || settings.guide.handles().is_empty() {
            return false;
        }
        let primary = egui::PointerButton::Primary;
        let stage = |p: Pos2| {
            let at = to_doc(p);
            DVec2::new(f64::from(at.x), f64::from(at.y))
        };
        if response.drag_started_by(primary) || response.clicked_by(primary) {
            let origin = ui.input(|i| i.pointer.press_origin());
            if let Some(at) = origin.or(response.interact_pointer_pos()).map(stage) {
                let reach = f64::from(HANDLE_REACH / scale.max(f32::EPSILON));
                settings.dragging = settings
                    .guide
                    .handle_near(at, reach)
                    .or_else(|| settings.guide.handle_near(at, f64::INFINITY));
            }
        }
        if let (Some(index), Some(p)) = (settings.dragging, response.interact_pointer_pos())
            && (response.dragged_by(primary) || response.clicked_by(primary))
        {
            settings.guide.move_handle(index, stage(p));
        }
        if response.drag_stopped_by(primary) || response.clicked_by(primary) {
            settings.dragging = None;
        }
        true
    }

    /// Draws the string being pulled, the ruler's track through the pointer before a stroke
    /// starts, and the ruler's points.
    pub(in crate::workspace) fn draw_steadying(
        &self,
        painter: &Painter,
        to_screen: impl Fn(Pos2) -> Pos2,
    ) {
        if !self.steadies() {
            return;
        }
        let screen = |p: DVec2| to_screen(Pos2::new(p.x as f32, p.y as f32));
        if let Some((tail, pen)) = self.steady_stroke.as_ref().and_then(|s| s.steady.string()) {
            let (tail, pen) = (
                screen(DVec2::new(tail.x, tail.y)),
                screen(DVec2::new(pen.x, pen.y)),
            );
            painter.line_segment([tail, pen], Stroke::new(1.5, STRING_INK));
            painter.circle_stroke(pen, 4.0, Stroke::new(1.5, STRING_INK));
        }
        let guide = self.paint.steady.guide;
        if guide.kind == GuideKind::Off {
            return;
        }
        if self.freehand.is_empty()
            && !self.paint.steady.placing
            && let Some(at) = self.pointer_stage
        {
            for track in guide.preview(DVec2::new(f64::from(at.x), f64::from(at.y))) {
                let points: Vec<Pos2> = track.into_iter().map(screen).collect();
                painter.add(egui::Shape::line(points, Stroke::new(1.0, GUIDE_INK)));
            }
        }
        let radius = if self.paint.steady.placing {
            HANDLE_RADIUS * 1.4
        } else {
            HANDLE_RADIUS
        };
        for handle in guide.handles() {
            let at = screen(*handle);
            painter.circle_stroke(at, radius, Stroke::new(3.0, Color32::from_black_alpha(180)));
            painter.circle_stroke(at, radius, Stroke::new(1.5, HANDLE_INK));
            painter.circle_filled(at, 1.5, HANDLE_INK);
        }
    }
}
