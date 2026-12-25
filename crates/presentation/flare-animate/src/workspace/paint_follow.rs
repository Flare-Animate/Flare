//! The current colors given to the selection as they are picked, as in Animate: with a drawing
//! selected, a color chosen in the Color panel, the wells or a swatch repaints it at once. A drag
//! in the picker is one undo step however many colors it passes through.

use egui::Color32;

use super::selection::step_label;
use super::tools::paint::rgba;
use super::*;

/// The colors as they were last seen, to tell what a pass changed.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct PaintSeen {
    fill: Color32,
    stroke: Color32,
    gradient: Option<GradientSeen>,
}

/// A gradient as last seen: radial, enabled ends, spread, end colour and inner stops.
type GradientSeen = (
    bool,
    bool,
    flare_document::Spread,
    Color32,
    Vec<(f32, Color32)>,
);

/// What [`Workspace::paint_follows_selection`] keeps between passes.
#[derive(Default)]
pub(super) struct PaintFollow {
    seen: Option<PaintSeen>,
    /// The undo step a drag in the picker is adding to.
    joining: Option<u64>,
}

impl PaintSeen {
    fn of(paint: &super::groups::Paint) -> Self {
        Self {
            fill: paint.fill,
            stroke: paint.stroke_color,
            gradient: paint.gradient_enabled.then(|| {
                (
                    paint.gradient_radial,
                    paint.gradient_vertical,
                    paint.gradient_spread,
                    paint.gradient_end,
                    paint.gradient_inner.clone(),
                )
            }),
        }
    }
}

impl Workspace {
    /// Repaints the selected shapes with the colors that changed since the last pass. Called once
    /// a pass, after the panels are drawn.
    pub(super) fn paint_follows_selection(&mut self, ctx: &egui::Context) {
        let now = PaintSeen::of(&self.paint);
        let before = self.paint.follow.seen.replace(now.clone());
        let held = ctx.input(|i| i.pointer.any_down());
        if let Some(before) = before
            && before != now
            && self.has_selection()
        {
            let fill_changed = before.fill != now.fill || before.gradient != now.gradient;
            let stroke_changed = before.stroke != now.stroke;
            self.recolor_selection(fill_changed, stroke_changed);
        }
        if !held {
            self.paint.follow.joining = None;
        }
    }

    fn recolor_selection(&mut self, fill_changed: bool, stroke_changed: bool) {
        let Some(scene) = self.scene_id() else { return };
        let fill = fill_changed.then(|| self.bucket_fill());
        let stroke = stroke_changed.then(|| rgba(self.paint.stroke_color));
        let label = step_label(&tr!(self, "opt-change-paint"));
        let mut joining = self.paint.follow.joining;
        for at in self.selection_all() {
            if !self.on_unlocked_layer(at) {
                continue;
            }
            let Some(commands) =
                flare_tools::paint::recolor(self.document(), scene, at, fill.as_ref(), stroke)
            else {
                continue;
            };
            match self.active_mut().apply_joining(commands, &label, joining) {
                Ok(Some(revision)) => joining = Some(revision),
                Ok(None) => {}
                Err(error) => return self.report(error.to_string()),
            }
        }
        self.paint.follow.joining = joining;
    }
}
