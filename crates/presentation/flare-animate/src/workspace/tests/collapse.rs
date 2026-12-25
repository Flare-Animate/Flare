//! Exercise the clickable headers and the two top bar switches through egui.
use super::layer_names::{click, find, settle};
use super::*;
use egui::{PointerButton, accesskit::Role};

struct Window {
    ws: Workspace,
    ctx: egui::Context,
    time: f64,
}

impl Window {
    fn new() -> Self {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        Self {
            ws: workspace(),
            ctx,
            time: 0.0,
        }
    }

    fn control(&mut self, name: &str, expanded: Option<bool>) -> Pos2 {
        settle(&mut self.ws, &self.ctx, &mut self.time);
        self.time += 0.1;
        let mut out = self
            .ctx
            .run_ui(input(self.time, vec![]), |ui| self.ws.show(ui));
        out.textures_delta.clear();
        let role = if expanded.is_some() {
            Role::DisclosureTriangle
        } else {
            Role::Button
        };
        let (_, node) = out
            .platform_output
            .accesskit_update
            .expect("tree")
            .nodes
            .into_iter()
            .find(|(_, n)| n.label() == Some(name) && n.role() == role)
            .unwrap_or_else(|| panic!("missing {name}"));
        assert_eq!(node.is_expanded(), expanded);
        let b = node.bounds().expect("bounds");
        Pos2::new(((b.x0 + b.x1) * 0.5) as f32, ((b.y0 + b.y1) * 0.5) as f32)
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

    fn toggle(&mut self, name: &str, expanded: Option<bool>) {
        let at = self.control(name, expanded);
        self.click(at);
    }

    fn text(&mut self, label: &str) -> Option<Pos2> {
        self.time += 0.1;
        find(&mut self.ws, &self.ctx, self.time, vec![], label)
    }
}

#[test]
fn one_section_can_fold_without_disturbing_its_neighbor() {
    let mut window = Window::new();
    window.ws.show_props_context(PropsContext::Document);
    let before = window.control("Publish Settings", Some(false));
    assert!(window.text("Flash (.swf)").is_none(), "folded at first");
    assert!(window.text("Scenes").is_some());
    window.toggle("Details", Some(true));
    assert!(window.text("Scenes").is_none());
    assert!(window.control("Publish Settings", Some(false)).y < before.y);
    window.toggle("Publish Settings", Some(false));
    assert!(window.text("Flash (.swf)").is_some());
    assert!(window.text("Scenes").is_none());
    window.toggle("Details", Some(false));
    assert!(window.text("Scenes").is_some());
    window.toggle("Publish Settings", Some(true));
    assert!(window.text("Flash (.swf)").is_none());
}

#[test]
fn preferences_categories_can_be_reopened() {
    let mut window = Window::new();
    window.ws.windows.preferences = true;
    window.toggle("General", Some(true));
    assert!(window.text("Interface size").is_none());
    window.toggle("General", Some(false));
    assert!(window.text("Interface size").is_some());
}

#[test]
fn folded_menus_still_offer_every_command_group() {
    let mut window = Window::new();
    window.toggle("Collapse menus", None);
    assert!(window.text("File").is_none());
    let more = window.text("»").expect("compact menu");
    window.click(more);
    for (name, _) in MENU_LAYOUT {
        let title = window.ws.menu_title(name);
        assert!(window.text(&title).is_some(), "{title}");
    }
    window.click(more);
    window.toggle("Expand menus", None);
    assert!(window.text("File").is_some());
    assert!(window.text("»").is_none());
}

#[test]
fn hiding_panels_gives_the_stage_their_space_and_preserves_the_layout() {
    for native in [false, true] {
        let mut window = Window::new();
        window.ws.set_native_menu(native);
        window.ws.perform(MenuAction::ShowLibrary);
        let at = window.control("Hide panels", None);
        let before = window.ws.stage_panel;
        let layout = window.ws.layout_json().expect("layout");
        window.click(at);
        assert!(window.ws.stage_panel.width() > before.width());
        assert!(window.ws.stage_panel.height() > before.height());
        assert!(!window.ws.pane_is_front(Pane::Library));
        assert!(window.text("Timeline").is_none());
        assert_eq!(layout, window.ws.layout_json().expect("layout"));
        window.toggle("Show panels", None);
        assert_eq!(window.ws.stage_panel, before);
        assert!(window.ws.pane_is_front(Pane::Library));
        window.toggle("Hide panels", None);
        window.ws.perform(MenuAction::ShowTimeline);
        assert!(window.ws.pane_is_front(Pane::Timeline));
        window.toggle("Hide panels", None);
        window.ws.perform(MenuAction::ShowProperties);
        assert!(window.ws.pane_is_front(Pane::Properties));
    }
}
