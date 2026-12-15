//! Panels can float in windows of their own, be closed, and come back from the Window menu.

use super::*;
use crate::workspace::rail::PanelChange;
use flare_dock::Pane;

#[test]
fn a_panel_floats_in_a_window_closes_and_the_window_menu_brings_it_back() {
    let mut ws = workspace();
    let ctx = egui::Context::default();
    run(&mut ws, &ctx, 0.0);
    ws.panels.change = Some(PanelChange::Float(Pane::Color));
    ws.apply_panel_change();
    assert!(ws.panels.layout.is_floating(Pane::Color));
    assert!(ws.pane_is_front(Pane::Color), "a floating panel is in view");
    for time in [0.1, 0.2] {
        run(&mut ws, &ctx, time);
    }
    flare_dock::check(&ws.panels.layout).expect("every panel once");
    ws.panels.change = Some(PanelChange::Close(Pane::Info));
    ws.apply_panel_change();
    assert!(ws.panels.layout.is_closed(Pane::Info));
    assert!(!ws.pane_is_front(Pane::Info));
    ws.perform(MenuAction::ShowInfo);
    assert!(
        !ws.panels.layout.is_closed(Pane::Info),
        "Window > Info opens it again"
    );
    ws.panels.change = Some(PanelChange::Dock(Pane::Color));
    ws.apply_panel_change();
    assert!(!ws.panels.layout.is_floating(Pane::Color));
    flare_dock::check(&ws.panels.layout).expect("every panel once");
    run(&mut ws, &ctx, 0.3);
}
