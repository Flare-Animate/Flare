//! A panel that has just moved, into the icon strip or into the dock, is lit for a moment where it
//! landed. An icon added at the end of a long strip, or a tab joining a busy stack, otherwise looks
//! like every other one, and the person has to go looking for where their panel went.

use super::*;

/// How long the light lasts, in seconds; it pulses twice and fades out over this time.
pub(crate) const ARRIVAL_SECONDS: f64 = 1.6;
const PULSES: f64 = 2.0;

/// The panel that moved last, and the egui time it was first drawn in its new place (`None` until
/// then, as the change is made where no clock is at hand).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Arrival {
    pub(crate) pane: Pane,
    since: Option<f64>,
}

impl Arrival {
    pub(crate) fn new(pane: Pane) -> Self {
        Self { pane, since: None }
    }
}

/// How strongly a panel is lit `elapsed` seconds after it arrived: 1 at first, then pulsing down
/// to 0 at `ARRIVAL_SECONDS`.
pub(crate) fn glow_at(elapsed: f64) -> f32 {
    let t = (elapsed / ARRIVAL_SECONDS).clamp(0.0, 1.0);
    let pulse = 0.5 + 0.5 * (std::f64::consts::TAU * PULSES * t).cos();
    // Never quite dark between the pulses until the end, so the light reads as one event.
    ((1.0 - t) * (0.35 + 0.65 * pulse)) as f32
}

impl Workspace {
    /// How strongly `pane` is lit now, 0 for every panel but the one that just arrived. While the
    /// light lasts it asks for the frames the fade needs; when it is over it is forgotten.
    pub(super) fn arrival_glow(&mut self, ctx: &egui::Context, pane: Pane) -> f32 {
        let Some(arrival) = self.panels.arrival.as_mut() else {
            return 0.0;
        };
        if arrival.pane != pane {
            return 0.0;
        }
        let now = ctx.input(|i| i.time);
        let since = *arrival.since.get_or_insert(now);
        let elapsed = now - since;
        if elapsed >= ARRIVAL_SECONDS {
            self.panels.arrival = None;
            return 0.0;
        }
        ctx.request_repaint();
        glow_at(elapsed)
    }
}

/// Lights `rect` in the accent: a tinted fill under a ring, both as strong as `glow`.
pub(super) fn paint_glow(painter: &egui::Painter, rect: egui::Rect, radius: f32, glow: f32) {
    if glow <= 0.0 {
        return;
    }
    let accent = flare_ui::theme::accent();
    painter.rect_filled(rect, radius, accent.gamma_multiply(0.35 * glow));
    painter.rect_stroke(
        rect.shrink(0.75),
        radius,
        egui::Stroke::new(1.5, accent.gamma_multiply(glow)),
        egui::StrokeKind::Inside,
    );
}
