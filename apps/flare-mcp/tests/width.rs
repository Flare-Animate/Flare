//! The width tools through the MCP server: a profile set, points added, moved and removed as
//! undoable steps, `width_show` reading them, and the refusals that change nothing.
#![allow(clippy::expect_used)]

mod common;

use common::fixture;
use serde_json::json;

#[tokio::test]
async fn a_profile_and_points_are_set_read_and_removed_as_undoable_steps() {
    let f = fixture(true, false).await;
    f.ok(
        "draw_line",
        json!({ "points": [[0.0, 0.0], [100.0, 0.0]], "width": 8.0 }),
    )
    .await;
    f.ok(
        "width_set_profile",
        json!({ "at": 0, "preset": "taper_both" }),
    )
    .await;
    let shown = f.ok("width_show", json!({ "at": 0 })).await;
    assert_eq!(shown["profile"], "taper_both", "{shown}");
    f.ok("width_set_profile", json!({ "at": 0, "preset": "uniform" }))
        .await;
    assert_eq!(
        f.ok("width_show", json!({ "at": 0 })).await["profile"],
        "uniform"
    );
    f.ok("undo", json!({})).await;
    assert_eq!(
        f.ok("width_show", json!({ "at": 0 })).await["profile"],
        "taper_both",
        "one undo brings it back"
    );
    // The taper's points are at 0, 0.5 and 1. A point at 0.25 goes between the first two.
    let added = f
        .ok(
            "width_add_point",
            json!({ "at": 0, "t": 0.25, "left": 3.0, "right": 3.0 }),
        )
        .await;
    assert_eq!(added["index"], 1, "{added}");
    f.ok("width_move_point", json!({ "at": 0, "index": 1, "t": 0.3 }))
        .await;
    let shown = f.ok("width_show", json!({ "at": 0 })).await;
    assert_eq!(shown["profile"], "custom");
    assert_eq!(
        shown["points"][1]["left"].as_f64(),
        Some(3.0),
        "a value left out stays: {shown}"
    );
    assert!((shown["points"][1]["t"].as_f64().expect("t") - 0.3).abs() < 1e-5);
    f.ok("width_remove_point", json!({ "at": 0, "index": 1 }))
        .await;
    assert_eq!(
        f.ok("width_show", json!({ "at": 0 })).await["profile"],
        "taper_both",
        "back to the preset"
    );
}

#[tokio::test]
async fn a_bad_width_edit_is_refused_and_needs_write_access() {
    let f = fixture(true, false).await;
    f.ok(
        "draw_line",
        json!({ "points": [[0.0, 0.0], [100.0, 0.0]], "width": 8.0 }),
    )
    .await;
    let (refused, text) = f
        .tool("width_set_profile", json!({ "at": 0, "preset": "wobbly" }))
        .await;
    assert!(
        refused && text.to_string().contains("no profile named"),
        "{text}"
    );
    let (refused, text) = f
        .tool("width_add_point", json!({ "at": 0, "t": 1.5 }))
        .await;
    assert!(
        refused && text.to_string().contains("between 0 and 1"),
        "{text}"
    );
    let (refused, text) = f
        .tool("width_move_point", json!({ "at": 0, "index": 4, "t": 0.5 }))
        .await;
    assert!(
        refused && text.to_string().contains("no width point 4"),
        "{text}"
    );
    let read_only = fixture(false, false).await;
    let (refused, _) = read_only
        .tool("width_set_profile", json!({ "at": 0, "preset": "bulge" }))
        .await;
    assert!(refused, "a width edit needs write access");
}

/// A writable server whose saved width profiles are kept in a settings file of the test's own.
async fn with_settings() -> (common::Fixture, std::path::PathBuf) {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("p.flare");
    let layer =
        flare_document::Layer::new(flare_core::LayerId::new(), "Layer 1", vec![]).expect("layer");
    let scene = flare_document::Scene::new(
        flare_core::SceneId::new(),
        "Scene 1",
        flare_document::Timeline::new(vec![layer]),
    );
    let rate = flare_core::FrameRate::new(24, 1).expect("rate");
    let stage = flare_document::Stage::new(40, 20, flare_core::Rgba8::WHITE).expect("stage");
    let document =
        flare_document::Document::new(flare_core::DocumentId::new(), rate, vec![scene], vec![])
            .expect("doc")
            .with_stage(stage);
    flare_storage::save(&document, &path).expect("save");
    let settings = dir.path().join("preferences.json");
    std::fs::write(&settings, r#"{"show_grid": true}"#).expect("settings");
    let fixture = common::serve_with(dir, path, true, false, |server| {
        server.with_settings_file(settings.clone())
    })
    .await;
    (fixture, settings)
}

#[tokio::test]
async fn a_saved_width_profile_is_kept_in_the_settings_and_given_to_another_stroke() {
    let (f, settings) = with_settings().await;
    f.ok(
        "draw_line",
        json!({ "points": [[0.0, 0.0], [100.0, 0.0]], "width": 8.0 }),
    )
    .await;
    f.ok("width_set_profile", json!({ "at": 0, "preset": "bulge" }))
        .await;
    let saved = f
        .ok("width_save_profile", json!({ "at": 0, "name": " Puffy " }))
        .await;
    assert_eq!(saved["saved"], "Puffy", "{saved}");
    let text = std::fs::read_to_string(&settings).expect("settings kept");
    assert!(
        text.contains("show_grid"),
        "other settings are kept: {text}"
    );
    assert_eq!(
        f.ok("width_saved_profiles", json!({})).await["saved_profiles"][0]["name"],
        "Puffy"
    );
    f.ok(
        "draw_line",
        json!({ "points": [[0.0, 20.0], [100.0, 20.0]], "width": 8.0, "object_drawing": true }),
    )
    .await;
    f.ok(
        "width_set_profile",
        json!({ "at": 0, "element": 1, "saved": "Puffy" }),
    )
    .await;
    assert_eq!(
        f.ok("width_show", json!({ "at": 0, "element": 1 })).await["profile"],
        "bulge"
    );
    let gone = f
        .ok("width_forget_profile", json!({ "name": "Puffy" }))
        .await;
    assert_eq!(gone["saved_profiles"], 0, "{gone}");
}

#[tokio::test]
async fn a_saved_profile_refused_by_name_or_for_a_stroke_without_one_changes_nothing() {
    let (f, _settings) = with_settings().await;
    f.ok(
        "draw_line",
        json!({ "points": [[0.0, 0.0], [100.0, 0.0]], "width": 8.0 }),
    )
    .await;
    let (failed, missing) = f
        .tool("width_set_profile", json!({ "at": 0, "saved": "Nope" }))
        .await;
    assert!(
        failed
            && missing
                .to_string()
                .contains("no saved profile named 'Nope'"),
        "{missing}"
    );
    let (failed, none) = f
        .tool("width_save_profile", json!({ "at": 0, "name": "Plain" }))
        .await;
    assert!(
        failed && none.to_string().contains("no width profile to save"),
        "{none}"
    );
    assert_eq!(
        f.ok("width_show", json!({ "at": 0 })).await["profile"],
        "uniform"
    );
}
