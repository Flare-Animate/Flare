//! The interactive tour over the real workspace: it starts and ends, the widgets it points at are
//! found where they were drawn, what the person does finishes the step that waits for it, a closed
//! panel is opened for the step that needs it, and a phone-width window gets the callout as a sheet.

use super::*;
use crate::workspace::tour::{Anchor, callout_position};

fn frames(ws: &mut Workspace, ctx: &egui::Context, count: u32) {
    for n in 0..count {
        run(ws, ctx, f64::from(n) / 30.0);
    }
}

fn index(ws: &Workspace) -> Option<usize> {
    ws.tour.as_ref().map(|t| t.index())
}

#[test]
fn a_tour_starts_over_the_workspace_and_an_unknown_one_does_nothing() {
    let mut ws = workspace();
    ws.set_home(true);
    ws.start_tour("nonsense");
    assert!(!ws.tour_active());
    assert!(ws.home_shown(), "nothing started, so Home stays");
    ws.start_tour("welcome");
    assert!(ws.tour_active());
    assert!(
        !ws.home_shown(),
        "the tour walks the real workspace, not Home"
    );
    ws.end_tour();
    assert!(!ws.tour_active());
}

#[test]
fn the_widgets_a_tour_points_at_are_registered_where_they_were_drawn() {
    let mut ws = workspace();
    let ctx = egui::Context::default();
    ws.start_tour("welcome");
    frames(&mut ws, &ctx, 3);
    for id in [
        "menu.file",
        "panel.tools",
        "panel.stage",
        "panel.timeline",
        "panel.properties",
        "bar.publish",
        "tool.pencil",
    ] {
        let rect = ws
            .tour_targets
            .get(id)
            .unwrap_or_else(|| panic!("{id} was not drawn"));
        assert!(rect.width() > 0.0 && rect.height() > 0.0, "{id} has a size");
        assert!(
            rect.right <= 1280.5 && rect.bottom <= 900.5,
            "{id} is inside the window"
        );
    }
}

#[test]
fn nothing_is_registered_when_no_tour_runs() {
    let mut ws = workspace();
    let ctx = egui::Context::default();
    frames(&mut ws, &ctx, 3);
    assert!(ws.tour_targets.is_empty());
}

#[test]
fn doing_what_a_step_waits_for_finishes_it_and_other_things_do_not() {
    let mut ws = workspace();
    ws.set_tool(Tool::Rectangle);
    ws.start_tour("draw");
    ws.perform(MenuAction::ShowRigs);
    assert_eq!(index(&ws), Some(0), "another action is not it");
    ws.set_tool(Tool::Pencil);
    assert_eq!(index(&ws), Some(1), "picking the pencil is");

    ws.start_tour("rig");
    ws.perform(MenuAction::ShowRigs);
    assert_eq!(index(&ws), Some(1), "opening Rigs ends step one");
}

#[test]
fn a_step_whose_panel_is_closed_opens_it_and_then_points_at_it() {
    let mut ws = workspace();
    let ctx = egui::Context::default();
    ws.start_tour("effects");
    ws.tour.as_mut().expect("tour").next();
    frames(&mut ws, &ctx, 4);
    assert!(
        ws.tour_targets.get("panel.effects").is_some(),
        "the Effects panel was opened for the step and found"
    );
}

#[test]
fn a_step_with_no_widget_on_screen_still_shows_and_escape_skips() {
    let mut ws = workspace();
    let ctx = egui::Context::default();
    ws.start_tour("publish");
    frames(&mut ws, &ctx, 2);
    for _ in 0..2 {
        ws.tour.as_mut().expect("tour").next();
        frames(&mut ws, &ctx, 2);
    }
    assert!(ws.tour_active());
    let escape = vec![Event::Key {
        key: Key::Escape,
        physical_key: Some(Key::Escape),
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }];
    pass(&mut ws, &ctx, input(1.0, escape));
    assert!(!ws.tour_active(), "Escape skips the tour");
}

#[test]
fn the_last_step_finishes_the_tour() {
    let mut ws = workspace();
    ws.start_tour("draw");
    for _ in 0..3 {
        ws.tour.as_mut().expect("tour").next();
    }
    let ctx = egui::Context::default();
    frames(&mut ws, &ctx, 2);
    assert!(!ws.tour_active(), "a finished tour is dropped");
}

#[test]
fn the_callout_sits_beside_the_light_on_a_wide_window_and_along_the_bottom_on_a_phone() {
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 900.0));
    let tools = Rect::from_min_size(Pos2::new(0.0, 50.0), Vec2::new(40.0, 400.0));
    assert!(matches!(
        callout_position(screen, Some(tools), false),
        Anchor::At(p) if p.x > 40.0
    ));
    assert!(matches!(
        callout_position(screen, Some(tools), true),
        Anchor::Bottom
    ));
    assert!(matches!(
        callout_position(screen, None, false),
        Anchor::Center
    ));
    assert!(matches!(
        callout_position(screen, Some(screen), false),
        Anchor::Center
    ));
    let corner = Rect::from_min_size(Pos2::new(1200.0, 800.0), Vec2::new(70.0, 80.0));
    if let Anchor::At(p) = callout_position(screen, Some(corner), false) {
        assert!(p.x >= 0.0 && p.y >= 0.0 && p.x < 1280.0 && p.y < 900.0);
    }
}

#[test]
fn the_welcome_tour_opens_the_panels_that_are_tabbed_behind_others() {
    let mut ws = workspace();
    let ctx = egui::Context::default();
    ws.start_tour("welcome");
    for _ in 0..4 {
        ws.tour.as_mut().expect("tour").next();
    }
    frames(&mut ws, &ctx, 4);
    assert!(
        ws.tour_targets.get("panel.library").is_some(),
        "Library is found"
    );
    ws.tour.as_mut().expect("tour").next();
    frames(&mut ws, &ctx, 4);
    assert!(
        ws.tour_targets.get("panel.properties").is_some(),
        "Properties is found"
    );
}
