//! Folding a stack out of the way and expanding one, through the buttons on its tabs, a double
//! click on a tab, and the icons of a stack folded beside the stage.
use super::layer_names::{click, find, settle};
use super::*;
use egui::{PointerButton, accesskit::Role};
use flare_dock::{FoldWay, stack_of};

const MINIMIZE: &str = "Minimize (or double-click a tab)";
const OPEN_AGAIN: &str = "Open again";
const EXPAND: &str = "Expand to fill the window";
const PUT_BACK: &str = "Put the panels back";

struct Window {
    ws: Workspace,
    ctx: egui::Context,
    time: f64,
}

impl Window {
    fn new() -> Self {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut window = Self {
            ws: workspace(),
            ctx,
            time: 0.0,
        };
        settle(&mut window.ws, &window.ctx, &mut window.time);
        window
    }

    /// Where every button named `name` is, top to bottom.
    fn buttons(&mut self, name: &str) -> Vec<Pos2> {
        self.time += 0.1;
        let mut out = self
            .ctx
            .run_ui(input(self.time, vec![]), |ui| self.ws.show(ui));
        out.textures_delta.clear();
        let mut found: Vec<Pos2> = out
            .platform_output
            .accesskit_update
            .expect("tree")
            .nodes
            .into_iter()
            .filter(|(_, n)| n.label() == Some(name) && n.role() == Role::Button)
            .filter_map(|(_, n)| n.bounds())
            .map(|b| Pos2::new(((b.x0 + b.x1) * 0.5) as f32, ((b.y0 + b.y1) * 0.5) as f32))
            .collect();
        found.sort_by(|a, b| a.y.total_cmp(&b.y));
        found
    }

    fn click(&mut self, at: Pos2) {
        click(
            &mut self.ws,
            &self.ctx,
            &mut self.time,
            at,
            PointerButton::Primary,
        );
        settle(&mut self.ws, &self.ctx, &mut self.time);
    }

    fn double_click(&mut self, at: Pos2) {
        click(
            &mut self.ws,
            &self.ctx,
            &mut self.time,
            at,
            PointerButton::Primary,
        );
        click(
            &mut self.ws,
            &self.ctx,
            &mut self.time,
            at,
            PointerButton::Primary,
        );
        settle(&mut self.ws, &self.ctx, &mut self.time);
    }

    fn text(&mut self, label: &str) -> Option<Pos2> {
        self.time += 0.1;
        find(&mut self.ws, &self.ctx, self.time, vec![], label)
    }

    fn stack(&self, pane: Pane) -> Rect {
        let tree = &self.ws.panels.layout.tree;
        let stack = stack_of(tree, pane).expect("in a stack");
        tree.tiles.rect(stack).expect("drawn")
    }

    fn folded(&self, pane: Pane) -> Option<FoldWay> {
        self.ws
            .panels
            .folds
            .folded(&self.ws.panels.layout.tree, pane)
    }
}

#[test]
fn the_minimize_button_folds_the_timeline_to_its_tabs_and_a_tab_opens_it_again() {
    let mut window = Window::new();
    let (stage, timeline) = (window.ws.stage_panel, window.stack(Pane::Timeline));
    let minimize = window.buttons(MINIMIZE);
    assert_eq!(
        minimize.len(),
        2,
        "the stack on the right and the timeline's"
    );
    window.click(*minimize.last().expect("the timeline's, lowest"));

    assert_eq!(window.folded(Pane::Timeline), Some(FoldWay::Down));
    let tabs = crate::workspace::dock::TAB_BAR_HEIGHT;
    assert!((window.stack(Pane::Timeline).height() - tabs).abs() < 0.5);
    assert!(window.ws.stage_panel.height() > stage.height() + timeline.height() - 30.0);
    assert_eq!(window.buttons(OPEN_AGAIN).len(), 1);

    let tab = window.text("Timeline").expect("its tab stays");
    window.click(tab);
    assert_eq!(window.folded(Pane::Timeline), None);
    assert!((window.stack(Pane::Timeline).height() - timeline.height()).abs() < 1.0);
    assert!((window.ws.stage_panel.height() - stage.height()).abs() < 1.0);
}

#[test]
fn a_double_click_on_a_tab_folds_the_stack_beside_the_stage_to_icons_that_open_it() {
    let mut window = Window::new();
    let side = window.stack(Pane::Properties).width();
    let tab = window.text("Properties").expect("tab");
    window.double_click(tab);

    assert_eq!(window.folded(Pane::Properties), Some(FoldWay::Side));
    assert!(window.stack(Pane::Properties).width() < 40.0);
    assert!(
        window.text("Properties").is_none(),
        "no tab row, only icons"
    );
    let library = window.buttons("Library");
    assert_eq!(library.len(), 1, "the folded stack's icon");
    window.click(library[0]);

    assert_eq!(window.folded(Pane::Properties), None);
    assert!((window.stack(Pane::Properties).width() - side).abs() < 1.0);
    assert!(
        window.ws.pane_is_front(Pane::Library),
        "the icon's panel is in front"
    );
}

#[test]
fn double_clicking_the_tab_of_a_folded_stack_opens_it_and_leaves_it_open() {
    let mut window = Window::new();
    let minimize = window.buttons(MINIMIZE);
    window.click(*minimize.last().expect("timeline's"));
    assert!(window.folded(Pane::Timeline).is_some());
    let tab = window.text("Timeline").expect("tab");
    window.double_click(tab);
    assert_eq!(window.folded(Pane::Timeline), None);
}

#[test]
fn expand_fills_the_window_with_one_stack_and_put_back_restores_the_rest() {
    let mut window = Window::new();
    let saved = window.ws.layout_json().expect("layout");
    let (stage, side) = (window.ws.stage_panel, window.stack(Pane::Properties));
    let expand = window.buttons(EXPAND);
    window.click(expand[0]);

    assert!(window.stack(Pane::Properties).width() > 1000.0);
    assert!(
        window.text("Timeline").is_none(),
        "the rest of the dock is out of sight"
    );
    assert!(
        window.buttons(MINIMIZE).is_empty(),
        "nothing folds while one is expanded"
    );
    assert_eq!(
        saved,
        window.ws.layout_json().expect("layout"),
        "nothing saved changes"
    );

    let put_back = window.buttons(PUT_BACK);
    window.click(put_back[0]);
    assert_eq!(window.ws.stage_panel, stage);
    assert_eq!(window.stack(Pane::Properties), side);
    assert!(window.text("Timeline").is_some());
}

#[test]
fn asking_for_a_panel_out_of_sight_puts_the_dock_back_and_opens_a_folded_stack() {
    let mut window = Window::new();
    let expand = window.buttons(EXPAND);
    window.click(expand[0]);
    window.ws.perform(MenuAction::ShowTimeline);
    settle(&mut window.ws, &window.ctx, &mut window.time);
    assert!(!window.ws.panels.folds.any_expanded());
    assert!(
        !window.ws.panels.layout.is_hidden(Pane::Timeline),
        "shown, not hidden"
    );
    assert!(window.text("Timeline").is_some());

    let tab = window.text("Properties").expect("tab");
    window.double_click(tab);
    assert!(window.folded(Pane::Properties).is_some());
    window.ws.perform(MenuAction::ShowLibrary);
    settle(&mut window.ws, &window.ctx, &mut window.time);
    assert_eq!(window.folded(Pane::Properties), None);
    assert!(window.ws.pane_is_front(Pane::Library));

    let minimize = window.buttons(MINIMIZE);
    window.click(*minimize.last().expect("timeline's"));
    window.ws.perform(MenuAction::ShowTimeline);
    settle(&mut window.ws, &window.ctx, &mut window.time);
    assert_eq!(
        window.folded(Pane::Timeline),
        None,
        "Window > Timeline opens it"
    );
    assert!(!window.ws.panels.layout.is_hidden(Pane::Timeline));
}

#[test]
fn a_new_workspace_or_a_reset_forgets_the_folds() {
    let mut window = Window::new();
    let minimize = window.buttons(MINIMIZE);
    window.click(*minimize.last().expect("timeline's"));
    assert!(window.folded(Pane::Timeline).is_some());
    window.ws.reset_layout();
    settle(&mut window.ws, &window.ctx, &mut window.time);
    assert_eq!(window.folded(Pane::Timeline), None);
}
