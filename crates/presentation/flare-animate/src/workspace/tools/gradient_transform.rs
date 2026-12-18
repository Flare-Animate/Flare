//! The Gradient Transform tool in the workspace: a click picks a shape with a gradient, whose
//! handles then show over it (`flare_tools::paint::gradient_transform`); a drag on one moves,
//! turns or sizes the gradient as it goes, and the whole drag is one undo step.

use egui::{Color32, Painter, Pos2, Stroke};
use flare_document::{Gradient, GradientKind};
use flare_tools::paint::gradient_transform::{self as gt, GradientHandle};
use glamx::DVec2;

use crate::workspace::selection::step_label;
use crate::workspace::*;

/// A handle being dragged: the shape, the handle, where the press was, the gradient as it was
/// then, and the undo step the drag's changes join.
#[derive(Default)]
pub(in crate::workspace) struct GradientDrag {
    held: Option<Held>,
}

struct Held {
    at: SpanRef,
    handle: GradientHandle,
    from: Pos2,
    gradient: Gradient,
    joining: Option<u64>,
}

fn stage(p: Pos2) -> DVec2 {
    DVec2::new(f64::from(p.x), f64::from(p.y))
}

impl Workspace {
    pub(in crate::workspace) fn gradient_held(&self) -> bool {
        self.springs.gradient.held.is_some()
    }

    /// The selected shape with a gradient, and its gradient.
    fn selected_gradient(&self) -> Option<(SpanRef, Gradient)> {
        let scene = self.scene_id()?;
        self.selection_all()
            .into_iter()
            .find_map(|at| Some((at, gt::gradient_at(self.document(), scene, at)?)))
    }

    /// A press with the tool: on a handle of the selected shape's gradient it takes hold of it;
    /// elsewhere it picks what is there, whose handles then show.
    pub(in crate::workspace) fn begin_gradient_drag(&mut self, point: Pos2) {
        let reach = f64::from(self.handle_radius);
        let on_handle = |ws: &Self| {
            let (at, gradient) = ws.selected_gradient()?;
            let handle = gt::handle_at(&gradient, stage(point), reach)?;
            Some(Held {
                at,
                handle,
                from: point,
                gradient,
                joining: None,
            })
        };
        if let Some(held) = on_handle(self) {
            self.springs.gradient.held = Some(held);
            return;
        }
        self.select_at(point, false);
        self.springs.gradient.held = on_handle(self);
        if self.has_selection() && self.selected_gradient().is_none() {
            self.report(tr!(self, "tools-gradient-none"));
        }
    }

    pub(in crate::workspace) fn update_gradient_drag(&mut self, point: Pos2) {
        let Some(scene) = self.scene_id() else { return };
        let Some(held) = &self.springs.gradient.held else {
            return;
        };
        let delta = stage(point) - stage(held.from);
        let Some(gradient) = gt::dragged(&held.gradient, held.handle, delta) else {
            return;
        };
        let (at, joining) = (held.at, held.joining);
        let Some(commands) = gt::set_gradient(self.document(), scene, at, gradient) else {
            return;
        };
        let label = step_label(&tr!(self, "tools-name-gradient-transform"));
        match self.active_mut().apply_joining(commands, &label, joining) {
            Ok(Some(revision)) => {
                if let Some(held) = &mut self.springs.gradient.held {
                    held.joining = Some(revision);
                }
            }
            Ok(None) => {}
            Err(error) => self.report(error.to_string()),
        }
    }

    /// Lets go of the handle. A cancelled drag takes back what it changed.
    pub(in crate::workspace) fn end_gradient_drag(&mut self, cancelled: bool) {
        let Some(held) = self.springs.gradient.held.take() else {
            return;
        };
        if cancelled && held.joining == Some(self.active().revision()) {
            self.undo();
        }
    }

    /// Drops a drag in progress, taking back what it changed.
    pub(in crate::workspace) fn cancel_gradient_drag(&mut self) -> bool {
        let held = self.springs.gradient.held.is_some();
        self.end_gradient_drag(true);
        held
    }

    /// The selected gradient's line or circle and its handles, with the tool in hand.
    pub(in crate::workspace) fn draw_gradient_handles(
        &self,
        painter: &Painter,
        to_screen: impl Fn(Pos2) -> Pos2,
    ) {
        if self.tool != Tool::GradientTransform {
            return;
        }
        let Some((_, gradient)) = self.selected_gradient() else {
            return;
        };
        let screen = |p: DVec2| to_screen(Pos2::new(p.x as f32, p.y as f32));
        let (from, to) = (
            screen(gradient.from().as_vec()),
            screen(gradient.to().as_vec()),
        );
        let ink = Stroke::new(1.5, ANCHOR_INK);
        let shade = Stroke::new(3.0, Color32::from_black_alpha(160));
        match gradient.kind() {
            GradientKind::Linear => {
                painter.line_segment([from, to], shade);
                painter.line_segment([from, to], ink);
            }
            GradientKind::Radial => {
                let radius = from.distance(to);
                painter.circle_stroke(from, radius, shade);
                painter.circle_stroke(from, radius, ink);
                painter.line_segment([from, to], Stroke::new(1.0, ANCHOR_INK));
            }
        }
        for (handle, at) in gt::handles(&gradient) {
            let at = screen(at);
            match handle {
                // The handle that moves it whole is round; the ends are square.
                GradientHandle::Middle => {
                    painter.circle_filled(at, 5.0, Color32::WHITE);
                    painter.circle_stroke(at, 5.0, ink);
                }
                GradientHandle::Start | GradientHandle::End => {
                    let square = egui::Rect::from_center_size(at, egui::vec2(9.0, 9.0));
                    painter.rect_filled(square, 0.0, Color32::WHITE);
                    painter.rect_stroke(square, 0.0, ink, egui::StrokeKind::Inside);
                }
            }
        }
    }
}
