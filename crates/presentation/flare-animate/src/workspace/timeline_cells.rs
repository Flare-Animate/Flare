//! The frame cells of the timeline: a short tick at the foot of each frame, a dot where a
//! keyframe starts and a box on the last frame a held keyframe covers, so frames can be told apart
//! and counted without a grid of lines across every row.

use egui::{Color32, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2};
use flare_document::{Content, FrameSpan};

/// Narrower than this, a frame has no room for a tick of its own.
const MIN_CELL: f32 = 5.0;

/// How tall the tick at the foot of a frame is.
const TICK: f32 = 3.0;

/// The frames, out of `frames`, whose columns touch the visible range `from_x..=to_x` when frame 0
/// starts at `track_x` and each is `per_frame` wide.
pub(super) fn visible_frames(
    from_x: f32,
    to_x: f32,
    track_x: f32,
    per_frame: f32,
    frames: u32,
) -> std::ops::Range<u32> {
    if !(per_frame > 0.0 && per_frame.is_finite()) || !from_x.is_finite() || !to_x.is_finite() {
        return 0..0;
    }
    let first = ((from_x - track_x) / per_frame).floor().max(0.0);
    let last = ((to_x - track_x) / per_frame).ceil().max(0.0);
    let (first, last) = (first.min(f32::from(u16::MAX) * 1e3), last.min(f32::MAX));
    (first as u32).min(frames)..(last as u32).min(frames)
}

/// The cells of one row of empty frames: only a short tick at the foot of each frame, in the lit
/// text color, faintly, so it shows on a dark theme and a light.
pub(super) fn grid_lines(
    painter: &Painter,
    track_x: f32,
    y: f32,
    row: f32,
    per_frame: f32,
    frames: u32,
) {
    let clip = painter.clip_rect();
    if per_frame < MIN_CELL {
        return;
    }
    let line = flare_ui::theme::text_strong().gamma_multiply(40.0 / 255.0);
    for f in visible_frames(clip.min.x, clip.max.x, track_x, per_frame, frames) {
        let x = track_x + f as f32 * per_frame;
        painter.vline(x, y + row - TICK..=y + row, Stroke::new(1.0, line));
    }
}

/// The marks on a span's bar: a line down its left edge, a tick at the foot of each frame, a dot
/// on its first frame (hollow when the keyframe holds nothing) and a box on its last when it holds
/// more than one.
pub(super) fn span_marks(painter: &Painter, bar: Rect, span: &FrameSpan, per_frame: f32) {
    let line = Color32::from_black_alpha(60);
    let frames = span.duration().get();
    let clip = painter.clip_rect();
    let shown = visible_frames(clip.min.x, clip.max.x, bar.min.x, per_frame, frames);
    for f in shown {
        let x = bar.min.x + f as f32 * per_frame;
        if f > 0 && per_frame >= MIN_CELL {
            painter.vline(x, bar.max.y - TICK..=bar.max.y, Stroke::new(1.0, line));
        }
    }
    // A thin black line where the keyframe begins, as in Animate, so where one drawing gives
    // way to the next reads at a glance along the row.
    if clip.x_range().contains(bar.min.x) {
        painter.vline(bar.min.x, bar.y_range(), Stroke::new(1.0, Color32::BLACK));
    }
    let middle = bar.center().y;
    let dot = Pos2::new(bar.min.x + per_frame.min(14.0) / 2.0, middle);
    if span.frozen().is_some() {
        // Frozen for export: an icy wash over the span and a snowflake for its dot, so what was
        // frozen (and can be unfrozen) reads at a glance.
        painter.rect_filled(bar, 0.0, Color32::from_rgba_unmultiplied(120, 200, 255, 70));
        snowflake(painter, dot, 4.0);
    } else if let Some(mark) = span.mark() {
        // A marked keyframe: a band of its color along the foot of the span, and its dot in that
        // color ringed in black, so the mark reads on any layer color and at any zoom.
        let color = mark_color(mark);
        let band = Rect::from_min_max(Pos2::new(bar.min.x, bar.max.y - 3.0), bar.max);
        painter.rect_filled(band, 0.0, color);
        painter.circle_filled(dot, 3.5, color);
        painter.circle_stroke(dot, 3.5, Stroke::new(1.0, Color32::BLACK));
    } else if matches!(span.content(), Content::Empty) {
        painter.circle_stroke(dot, 2.5, Stroke::new(1.0, Color32::BLACK));
    } else {
        painter.circle_filled(dot, 2.5, Color32::BLACK);
    }
    if frames > 1 && per_frame >= MIN_CELL {
        let last = Rect::from_min_size(
            Pos2::new(bar.max.x - per_frame, bar.min.y),
            Vec2::new(per_frame, bar.height()),
        )
        .shrink2(Vec2::new(1.5, 3.0));
        painter.rect_stroke(
            last,
            0.0,
            Stroke::new(1.0, Color32::BLACK),
            StrokeKind::Inside,
        );
    }
}

/// A six-armed snowflake of radius `r` at `at`: the mark of a keyframe frozen for export.
fn snowflake(painter: &Painter, at: Pos2, r: f32) {
    let ink = Stroke::new(1.2, Color32::from_rgb(0, 60, 140));
    for k in 0..3 {
        let turn = std::f32::consts::FRAC_PI_3 * k as f32 + std::f32::consts::FRAC_PI_2;
        let arm = Vec2::angled(turn) * r;
        painter.line_segment([at - arm, at + arm], ink);
    }
}

/// A clip's name along its bar, after the keyframe dot, cut to the bar's width (or to the part of
/// it in view, so a long clip scrolled into keeps its name showing at the left).
pub(super) fn clip_name(painter: &Painter, bar: Rect, name: String, per_frame: f32) {
    let left = bar.min.x.max(painter.clip_rect().min.x) + per_frame.min(14.0) + 2.0;
    let room = bar.max.x - left - 4.0;
    if room < 16.0 {
        return;
    }
    let galley =
        painter.fonts_mut(|fonts| layer_name(fonts, name, room, Color32::from_black_alpha(200)));
    let at = Pos2::new(left, bar.center().y - galley.size().y / 2.0);
    painter.galley(at, galley, Color32::BLACK);
}

/// A keyframe mark as the timeline paints it.
pub(super) fn mark_color(mark: flare_core::Rgba8) -> Color32 {
    Color32::from_rgb(mark.r, mark.g, mark.b)
}

/// A layer's name laid out on one line no wider than `max_width`, ending in an ellipsis when it is
/// cut, so a long name (a sound layer's file name) stops before the toggles beside it.
pub(super) fn layer_name(
    fonts: &mut egui::epaint::text::FontsView<'_>,
    name: String,
    max_width: f32,
    color: Color32,
) -> std::sync::Arc<egui::Galley> {
    let mut job =
        egui::text::LayoutJob::simple_singleline(name, egui::FontId::proportional(12.0), color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_width.max(0.0));
    fonts.layout_job(job)
}

#[cfg(test)]
#[path = "timeline_cells_tests.rs"]
mod tests;
