use super::*;

fn click_at(ws: &mut Workspace, ctx: &egui::Context, at: Pos2, time: f64) {
    let click = |pressed| Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    pass(ws, ctx, input(time, vec![Event::PointerMoved(at)]));
    pass(ws, ctx, input(time + 0.05, vec![click(true)]));
    pass(ws, ctx, input(time + 0.1, vec![click(false)]));
}

fn icon_of(ws: &Workspace, pane: Pane) -> Rect {
    ws.panels
        .icons
        .iter()
        .find(|(p, _)| *p == pane)
        .map(|(_, r)| *r)
        .expect("the panel has an icon in the rail")
}

#[test]
fn every_panel_that_can_be_kept_in_the_strip_has_an_icon_of_its_own() {
    let mut icons = std::collections::HashSet::new();
    for pane in Pane::ALL {
        match pane.rail_icon() {
            Some(icon) => {
                assert!(flare_ui::icons::exists(icon), "{pane:?}: {icon}");
                assert!(icons.insert(icon), "{pane:?} shares {icon}");
            }
            None => assert!(
                matches!(
                    pane,
                    Pane::Tools | Pane::Stage | Pane::Timeline | Pane::Output
                ),
                "{pane:?} has no icon"
            ),
        }
    }
}

#[test]
fn the_rail_shows_the_strip_in_its_order_and_nothing_docked() {
    let mut ws = workspace();
    let ctx = egui::Context::default();
    run(&mut ws, &ctx, 0.0);
    let shown: Vec<Pane> = ws.panels.icons.iter().map(|(p, _)| *p).collect();
    assert_eq!(shown, flare_dock::DEFAULT_STRIP.to_vec());
    assert!(
        ws.panels
            .icons
            .windows(2)
            .all(|w| w[0].1.top() < w[1].1.top())
    );
}

#[test]
fn showing_a_strip_panel_opens_it_beside_the_strip_and_properties_stays_in_view() {
    let mut ws = workspace();
    assert!(ws.pane_is_front(Pane::Properties));
    assert!(!ws.pane_is_front(Pane::Color));
    ws.perform(MenuAction::ShowColor);
    assert!(ws.pane_is_front(Pane::Color));
    assert!(ws.pane_is_front(Pane::Properties), "not covered");
    ws.perform(MenuAction::ShowInfo);
    assert!(ws.pane_is_front(Pane::Info) && !ws.pane_is_front(Pane::Color));
    // A docked panel is brought forward in its stack as before.
    ws.perform(MenuAction::ShowLibrary);
    assert!(ws.pane_is_front(Pane::Library) && !ws.pane_is_front(Pane::Properties));
}

#[test]
fn clicking_an_icon_opens_its_panel_and_a_second_click_or_a_press_on_the_stage_puts_it_away() {
    let mut ws = workspace();
    let ctx = egui::Context::default();
    run(&mut ws, &ctx, 0.0);
    run(&mut ws, &ctx, 0.1);
    let color = icon_of(&ws, Pane::Color).center();
    click_at(&mut ws, &ctx, color, 0.2);
    run(&mut ws, &ctx, 0.4);
    assert_eq!(ws.panels.flyout, Some(Pane::Color));
    assert!(ws.pane_is_front(Pane::Properties));
    click_at(&mut ws, &ctx, color, 0.5);
    assert_eq!(ws.panels.flyout, None, "the same icon again puts it away");

    let align = icon_of(&ws, Pane::Align).center();
    click_at(&mut ws, &ctx, align, 0.7);
    run(&mut ws, &ctx, 0.9);
    assert_eq!(ws.panels.flyout, Some(Pane::Align));
    // A press inside the panel keeps it.
    let inside = Pos2::new(
        1280.0 - crate::workspace::rail::rail_width(false) - 40.0,
        icon_of(&ws, Pane::Align).center().y + 30.0,
    );
    click_at(&mut ws, &ctx, inside, 1.0);
    assert_eq!(ws.panels.flyout, Some(Pane::Align), "kept");
    // A press on the stage puts it away.
    click_at(&mut ws, &ctx, Pos2::new(300.0, 300.0), 1.2);
    assert_eq!(ws.panels.flyout, None);
}

#[test]
fn escape_puts_the_open_panel_away() {
    let mut ws = workspace();
    let ctx = egui::Context::default();
    ws.perform(MenuAction::ShowHistory);
    run(&mut ws, &ctx, 0.0);
    assert_eq!(ws.panels.flyout, Some(Pane::History));
    pass(
        &mut ws,
        &ctx,
        input(0.1, vec![key(Key::Escape, Modifiers::NONE)]),
    );
    assert_eq!(ws.panels.flyout, None);
}

#[test]
fn docking_from_the_flyout_and_collapsing_a_tab_move_the_panel_and_keep_every_panel_once() {
    let mut ws = workspace();
    let ctx = egui::Context::default();
    ws.perform(MenuAction::ShowColor);
    ws.panels.change = Some(crate::workspace::rail::PanelChange::Dock(Pane::Color));
    ws.apply_panel_change();
    assert!(!ws.panels.layout.in_strip(Pane::Color));
    assert_eq!(
        ws.panels.flyout, None,
        "it is docked now, not open beside the strip"
    );
    assert!(ws.pane_is_front(Pane::Color), "in front of its stack");
    run(&mut ws, &ctx, 0.0);
    assert!(ws.panels.icons.iter().all(|(p, _)| *p != Pane::Color));

    ws.panels.change = Some(crate::workspace::rail::PanelChange::Collapse(
        Pane::Properties,
    ));
    ws.apply_panel_change();
    assert!(ws.panels.layout.in_strip(Pane::Properties));
    run(&mut ws, &ctx, 0.1);
    assert!(ws.panels.icons.iter().any(|(p, _)| *p == Pane::Properties));
    flare_dock::check(&ws.panels.layout).expect("every panel once");

    // The arrangement is kept between sessions with the strip.
    let json = ws.layout_json().expect("json");
    let mut again = workspace();
    again.restore_layout(&json).expect("restores");
    assert_eq!(again.panels.layout.strip, ws.panels.layout.strip);
    again.reset_layout();
    assert_eq!(
        again.panels.layout.strip,
        flare_dock::DEFAULT_STRIP.to_vec()
    );
}

#[test]
fn home_has_no_rail_to_show() {
    let mut ws = workspace();
    ws.set_home(true);
    assert!(!ws.document_controls_shown());
}

#[test]
fn a_screen_reader_finds_the_strip_icons_and_the_workspace_switcher_by_name() {
    let mut ws = workspace();
    let ctx = egui::Context::default();
    flare_ui::icons::install(&ctx);
    ctx.enable_accesskit();
    let mut labels = Vec::new();
    for step in 0..3 {
        let mut out = ctx.run_ui(input(f64::from(step) * 0.1, vec![]), |ui| ws.show(ui));
        out.textures_delta.clear();
        if let Some(update) = out.platform_output.accesskit_update {
            labels = update
                .nodes
                .iter()
                .filter(|(_, n)| n.role() == egui::accesskit::Role::Button)
                .filter_map(|(_, n)| n.label().map(str::to_owned))
                .collect();
        }
    }
    for wanted in ["Color", "Swatches", "History", "Workspaces: Essentials"] {
        assert!(labels.iter().any(|l| l == wanted), "{wanted}: {labels:?}");
    }
}

fn in_a_stack(ws: &Workspace, pane: Pane) -> bool {
    let tree = &ws.panels.layout.tree;
    let tile = tree.tiles.find_pane(&pane).expect("docked");
    matches!(
        tree.tiles.parent_of(tile).and_then(|p| tree.tiles.get(p)),
        Some(egui_tiles::Tile::Container(egui_tiles::Container::Tabs(_)))
    )
}

#[test]
fn a_docked_panel_on_its_own_keeps_its_tab_row_so_it_can_be_collapsed() {
    let mut ws = workspace();
    let ctx = egui::Context::default();
    // Properties left alone in its stack, and Info dropped bare beside it, as a drag onto the
    // edge of a split leaves a panel.
    ws.panels.layout.collapse(Pane::Library).expect("collapses");
    ws.panels.layout.collapse(Pane::Assets).expect("collapses");
    ws.panels.layout.dock(Pane::Info);
    let tree = &mut ws.panels.layout.tree;
    let info = tree.tiles.find_pane(&Pane::Info).expect("docked");
    let stack = tree.tiles.parent_of(info).expect("stack");
    let row = tree.tiles.parent_of(stack).expect("row");
    if let Some(egui_tiles::Tile::Container(c)) = tree.tiles.get_mut(stack) {
        c.remove_child(info);
    }
    if let Some(egui_tiles::Tile::Container(c)) = tree.tiles.get_mut(row) {
        c.add_child(info);
    }
    assert!(!in_a_stack(&ws, Pane::Info));
    run(&mut ws, &ctx, 0.0);
    run(&mut ws, &ctx, 0.1);
    assert!(in_a_stack(&ws, Pane::Info), "Info has its tab row back");
    assert!(
        in_a_stack(&ws, Pane::Properties),
        "a one-panel stack is kept"
    );
    assert!(!in_a_stack(&ws, Pane::Stage));
}

#[test]
fn the_light_on_a_moved_panel_starts_full_pulses_and_goes_out() {
    use crate::workspace::arrival::{ARRIVAL_SECONDS, glow_at};
    assert!((glow_at(0.0) - 1.0).abs() < 1e-6);
    assert_eq!(glow_at(ARRIVAL_SECONDS), 0.0);
    assert_eq!(glow_at(ARRIVAL_SECONDS * 3.0), 0.0);
    // It dims between the pulses and comes back, so it is seen as a blink, not a tint.
    let dip = glow_at(ARRIVAL_SECONDS / 4.0);
    let second = glow_at(ARRIVAL_SECONDS / 2.0);
    assert!(dip < second && second < glow_at(0.0), "{dip} {second}");
    assert!(dip > 0.0);
}

fn arrived(ws: &Workspace) -> Option<Pane> {
    ws.panels.arrival.map(|a| a.pane)
}

#[test]
fn a_panel_collapsed_to_the_strip_lights_its_icon_until_the_light_goes_out() {
    let mut ws = workspace();
    let ctx = egui::Context::default();
    run(&mut ws, &ctx, 0.0);
    assert_eq!(arrived(&ws), None, "nothing lit at the start");
    ws.panels.change = Some(crate::workspace::rail::PanelChange::Collapse(
        Pane::Properties,
    ));
    ws.apply_panel_change();
    assert_eq!(arrived(&ws), Some(Pane::Properties));
    // The light is timed from when the icon is first drawn, and only the strip draws it, so it
    // going out on time shows the rail is the one lighting it.
    run(&mut ws, &ctx, 10.0);
    run(
        &mut ws,
        &ctx,
        10.0 + crate::workspace::arrival::ARRIVAL_SECONDS * 0.5,
    );
    assert_eq!(arrived(&ws), Some(Pane::Properties), "still lit");
    let glow = ws.arrival_glow(&ctx, Pane::Properties);
    assert!(glow > 0.0, "lit while it lasts");
    assert_eq!(
        ws.arrival_glow(&ctx, Pane::Color),
        0.0,
        "only the one that moved"
    );
    run(
        &mut ws,
        &ctx,
        10.0 + crate::workspace::arrival::ARRIVAL_SECONDS + 0.1,
    );
    assert_eq!(arrived(&ws), None, "out and forgotten");
}

#[test]
fn a_panel_docked_from_the_strip_lights_its_tab_until_the_light_goes_out() {
    let mut ws = workspace();
    let ctx = egui::Context::default();
    ws.perform(MenuAction::ShowColor);
    run(&mut ws, &ctx, 0.0);
    ws.panels.change = Some(crate::workspace::rail::PanelChange::Dock(Pane::Color));
    ws.apply_panel_change();
    assert_eq!(arrived(&ws), Some(Pane::Color));
    run(&mut ws, &ctx, 5.0);
    run(&mut ws, &ctx, 5.5);
    assert_eq!(arrived(&ws), Some(Pane::Color), "still lit");
    // Only the dock's tab reads the light now, so it going out shows the tab is lit.
    run(
        &mut ws,
        &ctx,
        5.0 + crate::workspace::arrival::ARRIVAL_SECONDS + 0.1,
    );
    assert_eq!(arrived(&ws), None, "out and forgotten");
}

#[test]
fn hiding_the_timeline_lights_nothing() {
    let mut ws = workspace();
    ws.panels.change = Some(crate::workspace::rail::PanelChange::Hide(Pane::Timeline));
    ws.apply_panel_change();
    assert_eq!(arrived(&ws), None);
}
