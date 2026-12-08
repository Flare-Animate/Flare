//! The Tool tab shows only the paint the tool lays down: the Line and the Pencil only a stroke,
//! with a width that is never dimmed behind an Outline box.

use super::*;
use crate::workspace::panels::tool_paint;

/// Every text the Tool tab draws, after a few passes.
fn tool_tab_text(ws: &mut Workspace) -> Vec<String> {
    let ctx = egui::Context::default();
    flare_ui::icons::install(&ctx);
    let mut all = Vec::new();
    for step in 0..3 {
        let mut out = ctx.run_ui(input(f64::from(step) * 0.1, vec![]), |ui| ws.tool_tab(ui));
        out.textures_delta.clear();
        all = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::epaint::Shape::Text(t) => Some(t.galley.text().to_owned()),
                _ => None,
            })
            .collect();
    }
    all
}

#[test]
fn the_line_and_pencil_show_only_a_stroke_whose_width_is_never_dimmed() {
    for tool in [Tool::Line, Tool::Pencil] {
        assert_eq!(tool_paint(tool), (false, true), "{tool:?}");
        let mut ws = blank_workspace();
        ws.paint.stroke_enabled = false;
        ws.set_tool(tool);
        let text = tool_tab_text(&mut ws);
        for shown in ["opt-stroke", "opt-width"] {
            let word = ws.tr(shown);
            assert!(text.contains(&word), "{tool:?} shows {word}: {text:?}");
        }
        for hidden in ["opt-fill", "opt-outline", "opt-gradient-check"] {
            let word = ws.tr(hidden);
            assert!(!text.contains(&word), "{tool:?} hides {word}: {text:?}");
        }
    }
}

#[test]
fn a_tool_that_fills_keeps_its_outline_switch() {
    assert_eq!(tool_paint(Tool::Rectangle), (true, true));
    assert_eq!(tool_paint(Tool::Bucket), (true, false));
    assert_eq!(tool_paint(Tool::InkBottle), (false, true));
    let mut ws = blank_workspace();
    ws.set_tool(Tool::Rectangle);
    let text = tool_tab_text(&mut ws);
    let outline = ws.tr("opt-outline");
    assert!(text.contains(&outline), "{text:?}");
}
