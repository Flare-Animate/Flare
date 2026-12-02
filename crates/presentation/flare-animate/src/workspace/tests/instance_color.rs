//! The Color Effect section of Properties: set on the selected instance as one undo step, shown
//! with the values its style has, and blended by a motion tween.

use super::*;
use flare_core::Rgba8;
use flare_document::{ColorEffect, SymbolKind};

fn selected_instance() -> Workspace {
    let mut ws = workspace();
    ws.library.new_kind = SymbolKind::Graphic;
    draw_and_select(&mut ws);
    ws.convert_selection_to_symbol();
    assert!(ws.selected.is_some(), "the new instance is selected");
    ws
}

fn drawn(ws: &mut Workspace) -> Vec<String> {
    let ctx = egui::Context::default();
    flare_ui::icons::install(&ctx);
    let mut all = Vec::new();
    for step in 0..4 {
        let mut out = ctx.run_ui(input(f64::from(step) * 0.1, vec![]), |ui| ws.show(ui));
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
fn an_effect_on_the_selected_instance_is_one_undo_step() {
    let mut ws = selected_instance();
    let (_, now) = ws.selected_color_effect().expect("an instance has one");
    assert_eq!(now, ColorEffect::None);
    let tint = ColorEffect::Tint {
        color: Rgba8::opaque(0, 0, 255),
        amount: 0.5,
    };
    ws.set_selection_color_effect(tint);
    assert_eq!(ws.selected_color_effect().map(|(_, e)| e), Some(tint));
    ws.undo();
    assert_eq!(
        ws.selected_color_effect().map(|(_, e)| e),
        Some(ColorEffect::None)
    );
    ws.redo();
    assert_eq!(ws.selected_color_effect().map(|(_, e)| e), Some(tint));
}

#[test]
fn the_section_shows_the_style_and_the_values_it_has() {
    let mut ws = selected_instance();
    let text = drawn(&mut ws);
    assert!(text.iter().any(|t| t == "Color Effect"), "{text:?}");
    assert!(!text.iter().any(|t| t == "Tint color"), "{text:?}");
    ws.set_selection_color_effect(ColorEffect::Tint {
        color: Rgba8::opaque(255, 0, 0),
        amount: 0.4,
    });
    let text = drawn(&mut ws);
    for wanted in ["Tint", "Tint color", "40"] {
        assert!(text.iter().any(|t| t == wanted), "{wanted} in {text:?}");
    }
    assert!(
        text.iter().any(|t| t.contains("motion tween")),
        "says a tween blends it: {text:?}"
    );
    ws.set_selection_color_effect(ColorEffect::Advanced(
        ColorEffect::Brightness(-0.5).transform(),
    ));
    let text = drawn(&mut ws);
    for wanted in ["Advanced", "Red", "Green", "Blue", "50"] {
        assert!(text.iter().any(|t| t == wanted), "{wanted} in {text:?}");
    }
}

#[test]
fn the_stage_draws_the_effect() {
    let mut ws = selected_instance();
    let scene = ws.scene_id().expect("scene");
    let before = flare_eval::evaluate_frame(ws.document(), scene, 0).expect("frame");
    let fill = before.shapes[0].shape.fill();
    ws.set_selection_color_effect(ColorEffect::Brightness(1.0));
    let after = flare_eval::evaluate_frame(ws.document(), scene, 0).expect("frame");
    assert_eq!(
        after.shapes[0].shape.fill(),
        Rgba8::new(255, 255, 255, fill.a)
    );
}

#[test]
fn artwork_and_several_things_have_no_single_effect() {
    let mut ws = workspace();
    draw_and_select(&mut ws);
    assert!(ws.selected_color_effect().is_none(), "a shape has none");
    let mut ws = selected_instance();
    let mut other = ws.selected.expect("selected");
    other.start += 1;
    ws.also_selected.push(other);
    assert!(ws.selected_color_effect().is_none());
}
