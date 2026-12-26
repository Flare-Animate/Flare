//! The interface size: the design size to start with, chosen in Preferences, kept with them, and
//! applied to the whole window as egui's zoom.

use super::*;

fn texts(ws: &mut Workspace, ctx: &egui::Context, time: f64) -> Vec<String> {
    let mut out = ctx.run_ui(input(time, vec![]), |ui| ws.show(ui));
    out.textures_delta.clear();
    out.shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::epaint::Shape::Text(t) => Some(t.galley.text().to_owned()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_interface_starts_at_its_design_size() {
    let mut ws = Workspace::new(document(), None);
    assert_eq!(ws.preferences().interface_size, flare_ui::scale::DEFAULT);
    let ctx = egui::Context::default();
    flare_ui::icons::install(&ctx);
    run(&mut ws, &ctx, 0.0);
    run(&mut ws, &ctx, 0.1);
    assert!((ctx.zoom_factor() - flare_ui::scale::DEFAULT).abs() < 1e-4);
    assert!((ctx.zoom_factor() - 1.0).abs() < 1e-4);
}

#[test]
fn the_old_default_size_kept_by_an_older_file_is_read_as_the_new_one() {
    let mut ws = workspace();
    let mut prefs = ws.preferences();
    // A file from before the compact interface: no `interface_defaults`, the old default size.
    prefs.interface_size = flare_ui::scale::OLD_DEFAULT;
    prefs.interface_defaults = 0;
    ws.apply_preferences(&prefs);
    assert_eq!(ws.preferences().interface_size, flare_ui::scale::DEFAULT);
    // A size chosen by hand is kept, and so is the old default saved since.
    for (size, saved_under) in [(1.25, 0), (flare_ui::scale::OLD_DEFAULT, 1)] {
        prefs.interface_size = size;
        prefs.interface_defaults = saved_under;
        ws.apply_preferences(&prefs);
        assert_eq!(ws.preferences().interface_size, size);
    }
    // A file without the field at all reads as from before.
    let json = serde_json::to_value(ws.preferences()).expect("json");
    let mut json = json.as_object().expect("object").clone();
    json.remove("interface_defaults");
    json.insert("interface_size".into(), serde_json::json!(1.15));
    let old: crate::workspace::Preferences =
        serde_json::from_value(serde_json::Value::Object(json)).expect("reads");
    ws.apply_preferences(&old);
    assert_eq!(ws.preferences().interface_size, flare_ui::scale::DEFAULT);
}

#[test]
fn a_chosen_size_is_applied_kept_and_brought_into_range() {
    let mut ws = workspace();
    let ctx = egui::Context::default();
    flare_ui::icons::install(&ctx);
    let mut prefs = ws.preferences();
    prefs.interface_size = 1.5;
    ws.apply_preferences(&prefs);
    // The test window is 1280 by 900 points at whatever zoom is in force, so it is 1280 by 900 on
    // the screen at first, which leaves room for 4/3 and no more; at that it is larger, and 1.5 fits.
    run(&mut ws, &ctx, 0.0);
    run(&mut ws, &ctx, 0.1);
    assert!((ctx.zoom_factor() - 1280.0 / 960.0).abs() < 1e-3);
    // A new zoom takes hold at the pass after the one that sets it.
    run(&mut ws, &ctx, 0.15);
    run(&mut ws, &ctx, 0.17);
    assert!((ctx.zoom_factor() - 1.5).abs() < 1e-4);
    let mut fresh = workspace();
    fresh
        .restore_preferences(&ws.preferences_json().expect("json"))
        .expect("restored");
    assert_eq!(fresh.preferences().interface_size, 1.5);
    fresh
        .restore_preferences(r#"{"interface_size": 40.0}"#)
        .expect("odd");
    assert_eq!(fresh.preferences().interface_size, flare_ui::scale::MAX);
    // A file from before the setting starts at the default; Restore defaults goes back to it.
    fresh.restore_preferences("{}").expect("old file");
    assert_eq!(fresh.preferences().interface_size, flare_ui::scale::DEFAULT);
    ws.apply_preferences(&Preferences::default());
    run(&mut ws, &ctx, 0.2);
    run(&mut ws, &ctx, 0.3);
    assert!((ctx.zoom_factor() - flare_ui::scale::DEFAULT).abs() < 1e-4);
}

#[test]
fn the_size_row_is_in_general_and_in_the_chosen_language() {
    let mut ws = workspace();
    let ctx = egui::Context::default();
    flare_ui::icons::install(&ctx);
    ws.windows.preferences = true;
    let mut all = Vec::new();
    for step in 0..5 {
        all = texts(&mut ws, &ctx, f64::from(step) * 0.1);
    }
    for wanted in ["Interface size", "100%"] {
        assert!(all.iter().any(|t| t == wanted), "{wanted}: {all:?}");
    }
    let mut prefs = ws.preferences();
    prefs.language = "de".to_owned();
    ws.apply_preferences(&prefs);
    for step in 5..10 {
        all = texts(&mut ws, &ctx, f64::from(step) * 0.1);
    }
    assert!(all.iter().any(|t| t == "Größe der Oberfläche"), "{all:?}");
}

#[test]
fn half_size_can_be_picked_and_restored() {
    use super::layer_names::{click, find, settle};
    let mut ws = workspace();
    let ctx = egui::Context::default();
    ws.windows.preferences = true;
    let mut time = 0.0;
    for label in ["100%", "50%"] {
        settle(&mut ws, &ctx, &mut time);
        time += 0.1;
        let at = find(&mut ws, &ctx, time, vec![], label).expect("size in preferences");
        click(&mut ws, &ctx, &mut time, at, egui::PointerButton::Primary);
    }
    settle(&mut ws, &ctx, &mut time);
    assert_eq!(ctx.zoom_factor(), 0.5);
    let mut fresh = workspace();
    fresh
        .restore_preferences(&ws.preferences_json().expect("json"))
        .expect("restore");
    assert_eq!(fresh.preferences().interface_size, 0.5);
    fresh
        .restore_preferences(r#"{"interface_size": 0.01}"#)
        .expect("small");
    assert_eq!(fresh.preferences().interface_size, 0.5);
}
