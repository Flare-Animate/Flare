//! A sound's bar on the timeline, with its waveform drawn in it so a person can see where the
//! words and beats fall and key the drawing to them.

use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, Vec2};
use flare_audio::Peaks;

/// The bar's fill, the colour Animate's sound layers have always had.
const FILL: Color32 = Color32::from_rgb(214, 140, 60);
/// The waveform, dark on the fill so it reads in both themes.
const WAVE: Color32 = Color32::from_rgb(92, 50, 14);
/// A video clip's sound, a dark violet over the clip's own, faint enough to read its name over.
const CLIP_WAVE: Color32 = Color32::from_rgba_premultiplied(48, 32, 88, 110);

/// The most a quiet sound's waveform is enlarged: a soft recording (a tenth of full scale, say)
/// still fills the bar, while near-silence keeps looking like near-silence, not like sound.
const MAX_GAIN: f32 = 20.0;

/// How much the waveform of a sound whose loudest sample is `loudest` is enlarged so that sample
/// reaches the bar's edge: a quiet track drawn at its true size is a flat line a point high.
fn gain(loudest: f32) -> f32 {
    if loudest.is_finite() && loudest > 0.0 {
        (1.0 / loudest).min(MAX_GAIN)
    } else {
        1.0
    }
}

/// The shape of `peaks` across `bar`, one column a point, for only the columns that are on
/// screen (`clip`): the timeline repaints while playing, and a long sound runs far past the
/// panel's edge. `seconds_per_point` is how much of the sound one point covers. Each column is
/// a line from the lowest to the highest sample under it, about the bar's middle; silence is a
/// one-point line, so a quiet stretch still reads as part of the sound. The shape is enlarged
/// to the sound's loudest sample (see [`gain`]), as audio editors draw it.
pub(super) fn waveform(
    bar: Rect,
    clip: Rect,
    peaks: &Peaks,
    seconds_per_point: f64,
    stroke: Stroke,
) -> Vec<Shape> {
    let visible = bar.intersect(clip);
    let usable_scale = seconds_per_point.is_finite() && seconds_per_point > 0.0;
    if !visible.is_positive() || !usable_scale {
        return Vec::new();
    }
    let middle = bar.center().y;
    let half = (bar.height() / 2.0 - 1.0).max(0.5);
    let gain = gain(peaks.loudest());
    let first = (visible.min.x - bar.min.x).floor().max(0.0) as u32;
    let last = (visible.max.x - bar.min.x).ceil().max(0.0) as u32;
    (first..last)
        .filter_map(|column| {
            let from = f64::from(column) * seconds_per_point;
            let [low, high] = peaks.between(from, from + seconds_per_point)?;
            let x = bar.min.x + column as f32 + 0.5;
            let top = middle - (high * gain).clamp(-1.0, 1.0) * half;
            let bottom = (middle - (low * gain).clamp(-1.0, 1.0) * half).max(top + 1.0);
            Some(Shape::line_segment(
                [Pos2::new(x, top), Pos2::new(x, bottom)],
                stroke,
            ))
        })
        .collect()
}

/// Paints a sound's bar: the fill, the waveform once the sound is decoded, and its name. The
/// bar's left edge is `from_seconds` into the sound (a sound trimmed at its start skips that
/// much of it).
pub(super) fn sound_bar(
    painter: &Painter,
    bar: Rect,
    name: &str,
    peaks: Option<&Peaks>,
    from_seconds: f64,
    seconds_per_point: f64,
) {
    painter.rect_filled(bar, 2.0, FILL);
    if let Some(peaks) = peaks
        && seconds_per_point > 0.0
        && from_seconds.is_finite()
    {
        let lead = (from_seconds.max(0.0) / seconds_per_point) as f32;
        let whole = Rect::from_min_max(Pos2::new(bar.min.x - lead, bar.min.y), bar.max);
        painter.extend(waveform(
            whole.shrink2(Vec2::new(0.0, 1.0)),
            bar.intersect(painter.clip_rect()),
            peaks,
            seconds_per_point,
            Stroke::new(1.0, WAVE),
        ));
    }
    painter.text(
        bar.left_center() + Vec2::new(3.0, 0.0),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(10.0),
        Color32::BLACK,
    );
}

/// A video clip's sound along the clip's bar, so its beats show under the pictures they go
/// with: the bar's left edge is `from_seconds` into the sound (a clip trimmed at its start
/// skips that much of it).
pub(super) fn clip_wave(
    painter: &Painter,
    bar: Rect,
    peaks: &Peaks,
    from_seconds: f64,
    seconds_per_point: f64,
) {
    let on_screen = bar.intersect(painter.clip_rect());
    painter.extend(clip_wave_shapes(
        bar,
        on_screen,
        peaks,
        from_seconds,
        seconds_per_point,
    ));
}

/// The lines [`clip_wave`] paints, for the part of `bar` inside `clip`.
pub(super) fn clip_wave_shapes(
    bar: Rect,
    clip: Rect,
    peaks: &Peaks,
    from_seconds: f64,
    seconds_per_point: f64,
) -> Vec<Shape> {
    let usable = seconds_per_point > 0.0 && from_seconds.is_finite() && from_seconds >= 0.0;
    if !usable {
        return Vec::new();
    }
    // The whole sound laid out from where it would start, shown only over the clip.
    let lead = (from_seconds / seconds_per_point) as f32;
    let whole = Rect::from_min_max(Pos2::new(bar.min.x - lead, bar.min.y), bar.max);
    waveform(
        whole.shrink2(Vec2::new(0.0, 2.0)),
        bar.intersect(clip),
        peaks,
        seconds_per_point,
        Stroke::new(1.0, CLIP_WAVE),
    )
}

#[cfg(test)]
#[path = "timeline_sound_tests.rs"]
mod tests;
