//! `flare symbol color-effect` sets an instance's Color Effect, a motion tween blends it, and
//! the export draws it.

use super::*;

/// A red square symbol tweened from frame 0 to its keyframe at 4; returns the file and symbol.
fn tweened(dir: &Path) -> String {
    let file = path(dir);
    json(&["new", &file, "--width", "40", "--height", "40"]);
    let symbol = json(&[
        "add-symbol",
        &file,
        "Square",
        "--rect",
        "0",
        "0",
        "40",
        "40",
        "--color",
        "FF0000",
    ])["symbol"]
        .as_str()
        .expect("id")
        .to_owned();
    json(&["place", &file, &symbol, "--duration", "4", "--tween"]);
    json(&["place", &file, &symbol, "--start", "4", "--duration", "1"]);
    file
}

#[test]
fn a_tint_on_the_end_keyframe_is_blended_by_the_tween_and_drawn() {
    let dir = tempfile::tempdir().expect("dir");
    let file = tweened(dir.path());
    let set = json(&[
        "symbol",
        "color-effect",
        &file,
        "--at",
        "4",
        "--style",
        "tint",
        "--amount",
        "100",
        "--color",
        "#0000ff",
    ]);
    assert_eq!(set["changed"], true);
    assert_eq!(
        set["color_effect"],
        serde_json::json!({ "style": "tint", "percent": 100.0, "color": "#0000ff" })
    );
    // Half way through the tween the instance is half blue.
    let eval = json(&["eval", &file, "--frame", "2"]);
    let color = &eval["placed"][0]["color"];
    assert_eq!(color["multiply"][0], 0.5, "{eval}");
    assert_eq!(color["add"][2], 127.5, "{eval}");
    // The first keyframe has no effect, so nothing is said about color there.
    let first = json(&["eval", &file, "--frame", "0"]);
    assert!(first["placed"][0].get("color").is_none(), "{first}");
    let out = dir.path().join("end.png").to_string_lossy().into_owned();
    json(&["export", &file, &out, "--frame", "4"]);
    assert_eq!(pixel(&read_png(&out), 20, 20), [0, 0, 255, 255]);
    // The same effect again changes nothing.
    let again = json(&[
        "symbol",
        "color-effect",
        &file,
        "--at",
        "4",
        "--style",
        "tint",
        "--amount",
        "100",
        "--color",
        "0000FF",
    ]);
    assert_eq!(again["changed"], false);
}

#[test]
fn alpha_brightness_and_advanced_are_set_in_animates_units() {
    let dir = tempfile::tempdir().expect("dir");
    let file = tweened(dir.path());
    let alpha = json(&[
        "symbol",
        "color-effect",
        &file,
        "--at",
        "0",
        "--style",
        "alpha",
        "--amount",
        "25",
    ]);
    assert_eq!(alpha["color_effect"]["percent"], 25.0);
    let dark = json(&[
        "symbol",
        "color-effect",
        &file,
        "--at",
        "0",
        "--style",
        "brightness",
        "--amount",
        "-50",
    ]);
    assert_eq!(dark["color_effect"]["style"], "brightness");
    let advanced = json(&[
        "symbol",
        "color-effect",
        &file,
        "--at",
        "0",
        "--style",
        "advanced",
        "--multiply",
        "50,100,-100,100",
        "--add",
        "0,0,255,-10",
    ]);
    assert_eq!(
        advanced["color_effect"],
        serde_json::json!({
            "style": "advanced",
            "multiply": [50.0, 100.0, -100.0, 100.0],
            "add": [0.0, 0.0, 255.0, -10.0],
        })
    );
    let none = json(&[
        "symbol",
        "color-effect",
        &file,
        "--at",
        "0",
        "--style",
        "none",
    ]);
    assert_eq!(none["color_effect"]["style"], "none");
}

#[test]
fn a_missing_value_artwork_and_a_value_out_of_range_are_refused_with_a_reason() {
    let dir = tempfile::tempdir().expect("dir");
    let file = tweened(dir.path());
    for (args, says) in [
        (
            vec!["--at", "0", "--style", "tint", "--amount", "50"],
            "a color",
        ),
        (
            vec!["--at", "0", "--style", "alpha", "--amount", "150"],
            "alpha",
        ),
        (vec!["--at", "0", "--style", "sepia"], "sepia"),
        (
            vec!["--at", "9", "--style", "alpha", "--amount", "10"],
            "frame 9",
        ),
    ] {
        let mut full = vec!["symbol", "color-effect", file.as_str()];
        full.extend(args.iter().copied());
        let output = run(&full);
        assert!(!output.status.success(), "{args:?}");
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(error.contains(says), "{args:?}: {error}");
    }
    // Drawn artwork has no color effect of its own.
    json(&[
        "draw-rect",
        &file,
        "--rect",
        "0",
        "0",
        "5",
        "5",
        "--start",
        "6",
    ]);
    let output = run(&[
        "symbol",
        "color-effect",
        &file,
        "--at",
        "6",
        "--style",
        "alpha",
        "--amount",
        "10",
    ]);
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("symbol instance"), "{error}");
}
