//! A number field that works out arithmetic typed into it, as Inkscape's do: `1280/2` gives 640,
//! `45*3` gives 135 (`flare_core::arithmetic`). Dragging it is egui's own.

#[cfg(test)]
#[path = "number_field_tests.rs"]
mod tests;

/// A drag-or-type number field for `value` whose typed text may be a sum. Text that is not a
/// number or a sum leaves the value as it was, as egui's own field does.
pub fn number_field<Num: egui::emath::Numeric>(value: &mut Num) -> egui::DragValue<'_> {
    egui::DragValue::new(value).custom_parser(parse_number)
}

/// What a number field makes of typed text: its value worked out, or `None` when it is not a
/// number or a sum (`flare_core::arithmetic::evaluate`).
pub fn parse_number(text: &str) -> Option<f64> {
    flare_core::arithmetic::evaluate(text).ok()
}
