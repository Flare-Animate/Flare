//! The Edit Ease window: opened on a classic tween, one curve for all its parts or one each.

use super::tween_inspector::tweened_instance;
use super::*;
use flare_document::TweenProperty;

/// Draws the workspace with `events` and gives back where each text was drawn.
fn texts(
    ws: &mut Workspace,
    ctx: &egui::Context,
    time: f64,
    events: Vec<Event>,
) -> Vec<(String, Rect)> {
    let mut out = ctx.run_ui(input(time, events), |ui| ws.show(ui));
    out.textures_delta.clear();
    out.shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::epaint::Shape::Text(t) => Some((
                t.galley.text().to_owned(),
                t.galley.rect.translate(t.pos.to_vec2()),
            )),
            _ => None,
        })
        .collect()
}

fn click_text(ws: &mut Workspace, ctx: &egui::Context, time: &mut f64, text: &str) {
    let found = texts(ws, ctx, *time, vec![]);
    let at = found
        .iter()
        .find(|(t, _)| t == text)
        .map(|(_, r)| r.center())
        .unwrap_or_else(|| {
            panic!(
                "{text:?} in {:?}",
                found.iter().map(|f| &f.0).collect::<Vec<_>>()
            )
        });
    for (dt, pressed) in [(0.05, true), (0.1, false)] {
        let press = Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        texts(ws, ctx, *time + dt, vec![Event::PointerMoved(at), press]);
    }
    *time += 0.3;
    texts(ws, ctx, *time, vec![]);
}

#[test]
fn parting_the_eases_gives_each_part_the_curve_they_shared_and_one_part_changes_alone() {
    let mut ws = tweened_instance(0);
    let ctx = egui::Context::default();
    flare_ui::icons::install(&ctx);
    ws.ease_editor.open = true;
    let mut time = 1.0;
    texts(&mut ws, &ctx, time, vec![]);
    assert_eq!(
        ws.selection_property_eases(),
        None,
        "one curve for all at first"
    );
    let before = ws.active().revision();
    click_text(&mut ws, &ctx, &mut time, "One curve for all properties");
    let eases = ws.selection_property_eases().expect("parted");
    assert_eq!(ws.active().revision(), before + 1, "one undo step");
    // The classic ease, made the custom curve that draws it, on every part.
    let shared = eases.get(TweenProperty::Position).expect("position's");
    for part in TweenProperty::ALL {
        assert_eq!(eases.get(part), Some(shared), "{part:?}");
    }
    // The tabs show; one part takes a curve of its own, the others keep theirs.
    let shown: Vec<String> = texts(&mut ws, &ctx, time, vec![])
        .into_iter()
        .map(|t| t.0)
        .collect();
    for tab in ["Position", "Rotation", "Scale", "Color"] {
        assert!(shown.iter().any(|t| t == tab), "{tab}: {shown:?}");
    }
    click_text(&mut ws, &ctx, &mut time, "Scale");
    let bounce = flare_tools::tween::spec::build_interp("bounce", Some("out"), None, None).ok();
    ws.set_selection_property_ease(TweenProperty::Scale, bounce);
    let eases = ws.selection_property_eases().expect("still parted");
    assert_eq!(eases.get(TweenProperty::Scale), bounce);
    assert_eq!(eases.get(TweenProperty::Position), Some(shared));
    // And back to one curve for all.
    click_text(&mut ws, &ctx, &mut time, "One curve for all properties");
    assert_eq!(ws.selection_property_eases(), None);
    ws.undo();
    assert!(
        ws.selection_property_eases().is_some(),
        "undo parts them again"
    );
}

#[test]
fn the_preview_ball_is_off_until_preview_is_ticked() {
    let mut ws = tweened_instance(0);
    let ctx = egui::Context::default();
    flare_ui::icons::install(&ctx);
    ws.ease_editor.open = true;
    let mut time = 1.0;
    texts(&mut ws, &ctx, time, vec![]);
    assert!(!ws.ease_editor.preview, "off at first");
    click_text(&mut ws, &ctx, &mut time, "Preview");
    assert!(ws.ease_editor.preview, "ticked");
    click_text(&mut ws, &ctx, &mut time, "Preview");
    assert!(!ws.ease_editor.preview, "and off again");
}
