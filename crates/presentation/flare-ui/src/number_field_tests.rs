use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect};

use super::*;

#[test]
fn typed_text_is_worked_out() {
    assert_eq!(parse_number("1280/2"), Some(640.0));
    assert_eq!(parse_number("(1920 - 100) / 2"), Some(910.0));
    assert_eq!(parse_number("12"), Some(12.0));
    assert_eq!(parse_number("half"), None);
    assert_eq!(parse_number("1/0"), None);
}

fn input(time: f64, events: Vec<Event>) -> RawInput {
    RawInput {
        time: Some(time),
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 200.0))),
        events,
        ..RawInput::default()
    }
}

/// Clicks a number field holding `start` to edit it, types `text` and presses Enter, through
/// egui's own events, and returns the value the field leaves.
fn typed_into_field(start: f64, text: &str) -> f64 {
    let ctx = egui::Context::default();
    let mut value = start;
    let mut at = Rect::NOTHING;
    let frame = |events: Vec<Event>, time: f64, value: &mut f64, at: &mut Rect| {
        let mut output = ctx.run_ui(input(time, events), |ui| {
            *at = ui.add(number_field(value)).rect;
        });
        output.textures_delta.clear();
    };
    frame(vec![], 0.0, &mut value, &mut at);
    let middle = at.center();
    let press = |pressed| Event::PointerButton {
        pos: middle,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(
        vec![Event::PointerMoved(middle), press(true)],
        0.1,
        &mut value,
        &mut at,
    );
    frame(vec![press(false)], 0.15, &mut value, &mut at);
    frame(vec![], 0.2, &mut value, &mut at);
    // Everything the field held is replaced by what is typed.
    let select_all = Event::Key {
        key: Key::A,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    };
    frame(
        vec![select_all, Event::Text(text.to_owned())],
        0.3,
        &mut value,
        &mut at,
    );
    let enter = Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    frame(vec![enter], 0.4, &mut value, &mut at);
    frame(vec![], 0.5, &mut value, &mut at);
    value
}

#[test]
fn a_sum_typed_into_the_field_sets_its_value() {
    assert_eq!(typed_into_field(10.0, "1280/2"), 640.0);
}

#[test]
fn text_that_is_no_sum_leaves_the_value_alone() {
    assert_eq!(typed_into_field(10.0, "half of it"), 10.0);
}
