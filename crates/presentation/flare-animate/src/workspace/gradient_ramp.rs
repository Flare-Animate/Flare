//! The gradient ramp of the Color panel, as Animate's Color panel has it: the gradient drawn as a
//! bar with a marker under it for each colour stop. A click on a marker picks that stop, whose
//! colour the picker below then edits; a click on the bar adds a stop there; a marker between the
//! ends drags along the bar, and dragged down off it, it goes.

use egui::{Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};

use super::fill_stops::{MAX_INNER_STOPS, sample};

/// Which stop the Color panel's picker edits while a gradient is on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum StopPick {
    /// The first end, which is also the solid Fill colour.
    #[default]
    Start,
    /// A stop between the ends, by its place in the list.
    Inner(usize),
    /// The last end.
    End,
}

/// How far below the bar a marker is dragged before letting go of it takes the stop away.
const DROP_OFF: f32 = 24.0;
/// How near, across, a press must be to a marker to take it.
const MARKER_REACH: f32 = 6.0;

/// The stop whose marker is nearest `t` (0 to 1 along the bar) within `reach`, ends included.
pub(crate) fn stop_near(inner: &[(f32, Color32)], t: f32, reach: f32) -> Option<StopPick> {
    let ends = [(0.0, StopPick::Start), (1.0, StopPick::End)];
    ends.into_iter()
        .chain(
            inner
                .iter()
                .enumerate()
                .map(|(i, (offset, _))| (*offset, StopPick::Inner(i))),
        )
        .map(|(offset, pick)| ((offset - t).abs(), pick))
        .filter(|(d, _)| *d <= reach)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, pick)| pick)
}

/// Adds a stop at `t` in the colour the ramp has there, unless the gradient is full. Gives the
/// new stop.
pub(crate) fn add_stop(
    start: Color32,
    inner: &mut Vec<(f32, Color32)>,
    end: Color32,
    t: f32,
) -> Option<StopPick> {
    if inner.len() >= MAX_INNER_STOPS {
        return None;
    }
    let t = t.clamp(0.0, 1.0);
    inner.push((t, sample(start, inner, end, t)));
    let last = inner.len() - 1;
    Some(sort_keeping(inner, last))
}

/// Sorts the inner stops by offset and gives where the one at `index` went.
pub(crate) fn sort_keeping(inner: &mut [(f32, Color32)], index: usize) -> StopPick {
    let mut order: Vec<usize> = (0..inner.len()).collect();
    order.sort_by(|a, b| inner[*a].0.total_cmp(&inner[*b].0));
    let sorted: Vec<(f32, Color32)> = order.iter().map(|i| inner[*i]).collect();
    inner.copy_from_slice(&sorted);
    StopPick::Inner(order.iter().position(|i| *i == index).unwrap_or(0))
}

/// The ramp and its markers. Returns whether a stop was added, moved or taken away (the picked
/// stop changing alone is not a change to the gradient).
pub(crate) fn ramp(
    ui: &mut Ui,
    start: Color32,
    inner: &mut Vec<(f32, Color32)>,
    end: Color32,
    pick: &mut StopPick,
    hint: &str,
) -> bool {
    let width = ui.available_width().clamp(60.0, 420.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 32.0), Sense::click_and_drag());
    let bar = Rect::from_min_size(
        rect.min + Vec2::new(6.0, 0.0),
        Vec2::new(rect.width() - 12.0, 16.0),
    );
    let along = |x: f32| ((x - bar.min.x) / bar.width()).clamp(0.0, 1.0);
    let mut changed = false;
    if let StopPick::Inner(i) = *pick
        && i >= inner.len()
    {
        *pick = StopPick::Start;
    }
    let press = ui.input(|i| i.pointer.press_origin());
    if (response.drag_started() || response.clicked())
        && let Some(at) = press.or(response.interact_pointer_pos())
    {
        let reach = MARKER_REACH / bar.width().max(1.0);
        match stop_near(inner, along(at.x), reach) {
            Some(found) => *pick = found,
            None if response.clicked() && at.y <= bar.max.y => {
                if let Some(added) = add_stop(start, inner, end, along(at.x)) {
                    *pick = added;
                    changed = true;
                }
            }
            None => {}
        }
    }
    let mut leaving = false;
    if response.dragged()
        && let StopPick::Inner(i) = *pick
        && let Some(at) = response.interact_pointer_pos()
    {
        leaving = at.y > rect.max.y + DROP_OFF;
        if let Some(stop) = inner.get_mut(i) {
            stop.0 = along(at.x);
            *pick = sort_keeping(inner, i);
            changed = true;
        }
    }
    if response.drag_stopped()
        && let StopPick::Inner(i) = *pick
        && let Some(at) = response.interact_pointer_pos()
        && at.y > rect.max.y + DROP_OFF
        && i < inner.len()
    {
        inner.remove(i);
        *pick = StopPick::Start;
        changed = true;
    }
    let painter = ui.painter_at(rect.expand(2.0));
    let cells = 48;
    let step = bar.width() / cells as f32;
    for cell in 0..cells {
        let t = (cell as f32 + 0.5) / cells as f32;
        let cell_rect = Rect::from_min_size(
            bar.min + Vec2::new(step * cell as f32, 0.0),
            Vec2::new(step + 0.5, bar.height()),
        );
        painter.rect_filled(cell_rect, 0.0, sample(start, inner, end, t));
    }
    painter.rect_stroke(
        bar,
        2.0,
        ui.visuals().widgets.noninteractive.bg_stroke,
        egui::StrokeKind::Inside,
    );
    let markers = [(0.0, start, StopPick::Start), (1.0, end, StopPick::End)]
        .into_iter()
        .chain(
            inner
                .iter()
                .enumerate()
                .map(|(i, (offset, color))| (*offset, *color, StopPick::Inner(i))),
        );
    for (offset, color, which) in markers {
        let x = bar.min.x + offset * bar.width();
        let marker = Rect::from_min_size(Pos2::new(x - 4.0, bar.max.y + 2.0), Vec2::new(8.0, 11.0));
        let picked = which == *pick;
        let faded = if picked && leaving {
            color.gamma_multiply(0.3)
        } else {
            color
        };
        painter.rect_filled(marker, 1.0, faded);
        let edge = if picked {
            Stroke::new(2.0, flare_ui::theme::accent())
        } else {
            Stroke::new(1.0, Color32::from_gray(90))
        };
        painter.rect_stroke(marker, 1.0, edge, egui::StrokeKind::Outside);
    }
    response.on_hover_text(hint);
    changed
}

#[cfg(test)]
#[path = "gradient_ramp_tests.rs"]
mod tests;
