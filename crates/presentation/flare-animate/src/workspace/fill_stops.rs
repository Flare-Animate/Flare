//! The colour stops of a gradient in the Fill controls: the stops between a gradient's two ends,
//! their editor, and a strip that shows the whole ramp. The ends are the Fill and To colours.

use egui::{Color32, Rect, Sense, Ui, Vec2};
use flare_document::{GradientStop, MAX_GRADIENT_STOPS};
use flare_ui::color_picker::ColorTexts;

/// Most stops a person adds between the two ends: a gradient takes at most
/// [`MAX_GRADIENT_STOPS`], and its two ends are two of them.
pub(crate) const MAX_INNER_STOPS: usize = MAX_GRADIENT_STOPS - 2;

/// Words the stop editor shows, translated by the caller.
pub(crate) struct StopLabels {
    pub position: String,
    pub add: String,
    pub remove: String,
    pub preview: String,
}

/// The colour at `t` along the ramp `start`, the inner stops and `end`, mixed per channel in sRGB
/// as the renderer mixes them. Offsets outside 0 to 1 hold the nearest end.
pub(crate) fn sample(start: Color32, inner: &[(f32, Color32)], end: Color32, t: f32) -> Color32 {
    let t = if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) };
    let mut ramp = Vec::with_capacity(inner.len() + 2);
    ramp.push((0.0_f32, start));
    ramp.extend_from_slice(inner);
    ramp.push((1.0, end));
    for pair in ramp.windows(2) {
        let ((o0, c0), (o1, c1)) = (pair[0], pair[1]);
        if t <= o1 {
            let span = o1 - o0;
            let k = if span <= 0.0 {
                1.0
            } else {
                ((t - o0) / span).clamp(0.0, 1.0)
            };
            return mix(c0, c1, k);
        }
    }
    end
}

fn mix(a: Color32, b: Color32, k: f32) -> Color32 {
    let (a, b) = (a.to_array(), b.to_array());
    let channel =
        |i: usize| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * k).round() as u8;
    Color32::from_rgba_unmultiplied(channel(0), channel(1), channel(2), channel(3))
}

/// The stops a gradient is made of, from the ends and the inner stops, in order of offset. Inner
/// stops that are out of order are sorted first; offsets are kept inside 0 to 1.
pub(crate) fn model(start: Color32, inner: &[(f32, Color32)], end: Color32) -> Vec<GradientStop> {
    let mut sorted: Vec<(f32, Color32)> = inner
        .iter()
        .map(|(offset, color)| (offset.clamp(0.0, 1.0), *color))
        .collect();
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut stops = Vec::with_capacity(sorted.len() + 2);
    stops.push((0.0, start));
    stops.extend(sorted);
    stops.push((1.0, end));
    stops
        .into_iter()
        .filter_map(|(offset, color)| {
            let a = color.to_array();
            GradientStop::new(
                f64::from(offset),
                flare_core::Rgba8::new(a[0], a[1], a[2], a[3]),
            )
            .ok()
        })
        .collect()
}

/// The stop editor: one row for each inner stop (its position and colour, and a remove button),
/// and an add button that stops at [`MAX_INNER_STOPS`]. Returns whether anything changed.
pub(crate) fn editor(
    ui: &mut Ui,
    inner: &mut Vec<(f32, Color32)>,
    texts: &ColorTexts,
    labels: &StopLabels,
) -> bool {
    let mut changed = false;
    let mut remove = None;
    for (index, (offset, color)) in inner.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            let position = ui
                .add(
                    flare_ui::number_field(offset)
                        .range(0.0..=1.0)
                        .speed(0.01)
                        .fixed_decimals(2),
                )
                .on_hover_text(&labels.position);
            changed |= position.changed();
            changed |= flare_ui::color_picker::color_button(ui, color, texts).changed();
            if ui.small_button("×").on_hover_text(&labels.remove).clicked() {
                remove = Some(index);
            }
        });
    }
    if let Some(index) = remove {
        inner.remove(index);
        changed = true;
    }
    let full = inner.len() >= MAX_INNER_STOPS;
    ui.add_enabled_ui(!full, |ui| {
        if ui.button(&labels.add).clicked() {
            // A new stop goes half way, where it shows something.
            inner.push((0.5, Color32::from_gray(128)));
            changed = true;
        }
    });
    changed
}

/// A strip showing the ramp across the width of the panel.
pub(crate) fn preview(
    ui: &mut Ui,
    start: Color32,
    inner: &[(f32, Color32)],
    end: Color32,
    label: &str,
) {
    let width = ui.available_width().clamp(40.0, 240.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 14.0), Sense::hover());
    let cells = 32;
    let step = rect.width() / cells as f32;
    for cell in 0..cells {
        let t = (cell as f32 + 0.5) / cells as f32;
        let color = sample(start, inner, end, t);
        let cell_rect = Rect::from_min_size(
            rect.min + Vec2::new(step * cell as f32, 0.0),
            Vec2::new(step + 0.5, rect.height()),
        );
        ui.painter().rect_filled(cell_rect, 0.0, color);
    }
    ui.painter().rect_stroke(
        rect,
        2.0,
        ui.visuals().widgets.noninteractive.bg_stroke,
        egui::StrokeKind::Inside,
    );
    response.on_hover_text(label);
}

#[cfg(test)]
#[path = "fill_stops_tests.rs"]
mod tests;
