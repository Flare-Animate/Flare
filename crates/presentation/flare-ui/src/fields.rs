//! Controls that say what they are at a glance: a button that looks like one (its picture, its
//! name and a raised frame), a number field that looks like a place to type (sunk, quiet, with
//! the letter of its axis before it), and a dial for an angle, whose hand points the way the angle
//! does and turns when dragged around.

use egui::{Pos2, Response, Sense, Stroke, Ui, Vec2};

use crate::{icons, theme};

/// How wide the dial of an angle is.
const DIAL: f32 = 18.0;
/// A dial three times the usual size, for an angle that is a panel's main control (the turn
/// of the view), so it can be set by eye.
pub const LARGE_DIAL: f32 = DIAL * 3.0;
/// An angle dragged on the dial with Shift held snaps to multiples of this, in degrees.
const SNAP_DEGREES: f64 = 15.0;

/// A button that opens or does something, drawn so it reads as one: `icon`, then `text`, on a
/// raised fill with a border. `active` marks it while what it opens is open.
pub fn action_button(ui: &mut Ui, icon: &str, text: &str, active: bool) -> Response {
    let ink = if active {
        theme::text_strong()
    } else {
        theme::text()
    };
    let fill = if active {
        theme::accent().gamma_multiply(0.35)
    } else {
        theme::panel_raised()
    };
    let edge = if active {
        theme::accent()
    } else {
        theme::text_dim().gamma_multiply(0.6)
    };
    ui.add(
        egui::Button::image_and_text(
            icons::image(icon, 13.0, ink),
            egui::RichText::new(text).color(ink),
        )
        .fill(fill)
        .stroke(Stroke::new(1.0, edge))
        .corner_radius(4),
    )
}

/// A number field that looks like a place to type rather than a button: sunk into the panel,
/// with quiet text, and `axis` (X, Y, W, H...) dim before it when given.
pub fn quiet_number(ui: &mut Ui, axis: Option<&str>, field: egui::DragValue<'_>) -> Response {
    if let Some(axis) = axis {
        ui.label(egui::RichText::new(axis).small().color(theme::text_dim()));
    }
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;
        widgets.inactive.weak_bg_fill = theme::field();
        widgets.inactive.bg_fill = theme::field();
        widgets.inactive.bg_stroke = Stroke::new(1.0, theme::border());
        widgets.inactive.fg_stroke = Stroke::new(1.0, theme::text());
        ui.add(field)
    })
    .inner
}

/// The angle `toward` points at from `center`, in degrees, clockwise on screen from the right,
/// as the stage counts a turn; Shift held (`snap`) rounds it to 15 degrees. `None` on the center.
pub fn angle_toward(center: Pos2, toward: Pos2, snap: bool) -> Option<f64> {
    let d = toward - center;
    if !d.is_finite() || d.length() < 1.0 {
        return None;
    }
    let mut degrees = f64::from(d.y).atan2(f64::from(d.x)).to_degrees();
    if snap {
        degrees = (degrees / SNAP_DEGREES).round() * SNAP_DEGREES;
    }
    Some(degrees)
}

/// `degrees` brought into `range` by whole turns when a turn puts it there, else held at the
/// nearer end.
pub fn wrap_degrees(degrees: f64, range: &std::ops::RangeInclusive<f64>) -> f64 {
    let (min, max) = (*range.start(), *range.end());
    (-2..=2)
        .map(|turns| degrees + 360.0 * f64::from(turns))
        .find(|d| range.contains(d))
        .unwrap_or_else(|| degrees.clamp(min, max))
}

/// A small dial for an angle in degrees: a ring with a hand pointing the way the angle does
/// (clockwise from the right, as on the stage). Dragging or clicking around it sets the angle,
/// kept in `range`.
pub fn angle_dial(
    ui: &mut Ui,
    degrees: &mut f64,
    range: std::ops::RangeInclusive<f64>,
) -> Response {
    angle_dial_sized(ui, degrees, range, DIAL)
}

/// [`angle_dial`] `size` points across, for a dial that is the main control of its row.
pub fn angle_dial_sized(
    ui: &mut Ui,
    degrees: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    size: f32,
) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click_and_drag());
    if (response.dragged() || response.clicked())
        && let Some(at) = response.interact_pointer_pos()
        && let Some(angle) = angle_toward(rect.center(), at, ui.input(|i| i.modifiers.shift))
    {
        let wanted = wrap_degrees(angle, &range);
        if (wanted - *degrees).abs() > 1e-9 {
            *degrees = wanted;
            response.mark_changed();
        }
    }
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let radius = size / 2.0 - 1.0;
        let hot = response.hovered() || response.dragged();
        painter.circle(
            rect.center(),
            radius,
            theme::field(),
            Stroke::new(
                1.0,
                if hot {
                    theme::accent()
                } else {
                    theme::border()
                },
            ),
        );
        let turn = degrees.to_radians();
        let hand = Vec2::new(turn.cos() as f32, turn.sin() as f32) * (radius - 2.0);
        painter.line_segment(
            [rect.center(), rect.center() + hand],
            Stroke::new((size / 18.0).max(1.5), theme::accent()),
        );
        painter.circle_filled(rect.center(), (size / 18.0).max(1.5), theme::text());
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }
    response
}

/// An angle as a dial and its number side by side, the number kept in `range` and shown in
/// degrees. The response says it changed when either did.
pub fn angle_field(
    ui: &mut Ui,
    degrees: &mut f64,
    range: std::ops::RangeInclusive<f64>,
) -> Response {
    angle_field_sized(ui, degrees, range, DIAL)
}

/// [`angle_field`] with a dial `size` points across.
pub fn angle_field_sized(
    ui: &mut Ui,
    degrees: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    size: f32,
) -> Response {
    let dial = angle_dial_sized(ui, degrees, range.clone(), size);
    let number = quiet_number(
        ui,
        None,
        crate::number_field(degrees)
            .range(range)
            .speed(0.5)
            .max_decimals(1)
            .suffix("\u{b0}"),
    );
    dial.union(number)
}

#[cfg(test)]
#[path = "fields_tests.rs"]
mod tests;
