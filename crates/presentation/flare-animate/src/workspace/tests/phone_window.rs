//! The whole window at phone size: the status bar's controls stay inside the bar and the window.
//! The browser build showed the status bar half under the bottom edge: a touch button is forty
//! points tall in a bar that is twenty-four.

use super::*;

fn phone_input(time: f64) -> RawInput {
    RawInput {
        time: Some(time),
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(390.0, 844.0))),
        ..RawInput::default()
    }
}

/// Every labelled node of the window at 390 by 844, with its rectangle.
fn drawn(touch: bool) -> Vec<(String, Rect)> {
    let mut ws = workspace();
    ws.set_touch(touch);
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let mut found = Vec::new();
    for step in 0..4 {
        let mut out = ctx.run_ui(phone_input(f64::from(step) * 0.1), |ui| ws.show(ui));
        out.textures_delta.clear();
        found = out
            .platform_output
            .accesskit_update
            .into_iter()
            .flat_map(|u| u.nodes)
            .filter_map(|(_, n)| {
                let b = n.bounds()?;
                let rect = Rect::from_min_max(
                    Pos2::new(b.x0 as f32, b.y0 as f32),
                    Pos2::new(b.x1 as f32, b.y1 as f32),
                );
                Some((n.label()?.to_owned(), rect))
            })
            .collect();
    }
    found
}

#[test]
fn the_status_bar_stays_inside_the_window_for_a_finger_and_for_a_pointer() {
    for touch in [true, false] {
        let nodes = drawn(touch);
        let frame = nodes
            .iter()
            .find(|(label, _)| label.starts_with("Frame 1 /"))
            .unwrap_or_else(|| panic!("the status bar's frame button was not drawn: {touch}"));
        assert!(
            frame.1.bottom() <= 844.5 && frame.1.right() <= 390.5,
            "touch {touch}: the frame button {:?} is outside the 390 by 844 window",
            frame.1
        );
        assert!(
            frame.1.height() <= 24.0,
            "touch {touch}: taller than its bar"
        );
    }
}

#[test]
fn a_panel_opened_from_the_strip_on_a_phone_is_tall_enough_to_work_in() {
    let mut ws = workspace();
    ws.set_touch(true);
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let mut handle = None;
    for step in 0..5 {
        if step == 2 {
            ws.perform(flare_menubar::MenuAction::ShowGame);
        }
        let mut out = ctx.run_ui(phone_input(f64::from(step) * 0.1), |ui| ws.show(ui));
        out.textures_delta.clear();
        if step >= 3 {
            handle = out
                .platform_output
                .accesskit_update
                .into_iter()
                .flat_map(|u| u.nodes)
                .filter(|(_, n)| n.label() == Some("Resize panel"))
                .filter_map(|(_, n)| n.bounds())
                .map(|b| (b.y1 - b.y0) as f32)
                .reduce(f32::min);
        }
    }
    let height = handle.expect("the flyout's edge was drawn");
    assert!(
        height >= 844.0 * 0.6,
        "the flyout is only {height} points tall in an 844 window"
    );
}
