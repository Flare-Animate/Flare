//! `flare deform` puts a grid or a bend line on an instance or a keyframe, poses it, and the
//! export draws the artwork bent.

use super::*;

/// A 40 by 40 red square symbol placed at the top left of a 100 by 100 stage.
fn square(dir: &Path) -> String {
    let file = path(dir);
    json(&["new", &file, "--width", "100", "--height", "100"]);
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
    json(&["place", &file, &symbol, "--duration", "2"]);
    file
}

/// What a refused command says.
fn fails(args: &[&str]) -> String {
    let output = run(args);
    assert!(!output.status.success(), "{args:?} was refused");
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn export(dir: &Path, file: &str, name: &str) -> (Vec<u8>, u32, u32) {
    let out = dir.join(name).to_string_lossy().into_owned();
    json(&["export", file, &out, "--frame", "0"]);
    read_png(&out)
}

#[test]
fn a_grid_corner_pulled_out_stretches_the_drawing_and_it_can_be_taken_off() {
    let dir = tempfile::tempdir().expect("dir");
    let file = square(dir.path());
    let grid = json(&[
        "deform",
        "grid",
        &file,
        "--at",
        "0",
        "--columns",
        "3",
        "--rows",
        "3",
    ]);
    assert_eq!(grid["changed"], true);
    assert_eq!(grid["deformer"]["kind"], "grid");
    assert_eq!(
        grid["deformer"]["points"].as_array().expect("points").len(),
        9
    );
    assert_eq!(
        pixel(&export(dir.path(), &file, "before.png"), 60, 60)[0],
        255,
        "white there at first"
    );
    // The bottom right corner, point 8, pulled from (40, 40) out to (80, 80).
    let moved = json(&[
        "deform", "move", &file, "--at", "0", "--point", "8", "--to", "80,80",
    ]);
    assert_eq!(
        moved["deformer"]["points"][8],
        serde_json::json!([80.0, 80.0])
    );
    let bent = export(dir.path(), &file, "bent.png");
    assert_eq!(
        pixel(&bent, 60, 60),
        [255, 0, 0, 255],
        "the square reaches out there now"
    );
    assert_eq!(pixel(&bent, 90, 10)[1], 255, "and not up here");
    let shown = json(&["deform", "show", &file, "--at", "0"]);
    assert_eq!(shown["changed"], false);
    assert_eq!(shown["deformer"], moved["deformer"]);
    let removed = json(&["deform", "remove", &file, "--at", "0"]);
    assert!(removed["deformer"].is_null());
    assert_eq!(
        pixel(&export(dir.path(), &file, "after.png"), 60, 60)[1],
        255,
        "back to a square"
    );
}

#[test]
fn a_bend_line_goes_on_a_keyframe_and_wrong_arguments_are_refused() {
    let dir = tempfile::tempdir().expect("dir");
    let file = square(dir.path());
    let bend = json(&[
        "deform",
        "bend",
        &file,
        "--at",
        "0",
        "--on",
        "keyframe",
        "--points",
        "3",
        "--direction",
        "vertical",
    ]);
    assert_eq!(bend["deformer"]["kind"], "bend");
    assert_eq!(
        bend["deformer"]["rest"],
        serde_json::json!([[20.0, 0.0], [20.0, 20.0], [20.0, 40.0]])
    );
    let refused = fails(&["deform", "grid", &file, "--at", "0", "--columns", "1"]);
    assert!(refused.contains("2 to 16"), "{refused}");
    let wrong = fails(&["deform", "show", &file, "--at", "0", "--on", "layer"]);
    assert!(wrong.contains("instance or keyframe"), "{wrong}");
}

#[test]
fn a_preset_poses_a_deformer_and_a_bend_line_point_gets_a_kind_and_handles() {
    let dir = tempfile::tempdir().expect("dir");
    let file = square(dir.path());
    json(&["deform", "grid", &file, "--at", "0"]);
    let squash = json(&["deform", "preset", &file, "--at", "0", "--name", "squash"]);
    assert_eq!(squash["changed"], true);
    assert!(
        squash["deformer"]["points"][0][1].as_f64().expect("y") > 5.0,
        "the top came down"
    );
    let refused = fails(&["deform", "preset", &file, "--at", "0", "--name", "c"]);
    assert!(refused.contains("other kind"), "{refused}");
    json(&["deform", "bend", &file, "--at", "0", "--points", "5"]);
    json(&["deform", "preset", &file, "--at", "0", "--name", "s"]);
    let cusp = json(&[
        "deform", "vertex", &file, "--at", "0", "--point", "2", "--kind", "cusp",
    ]);
    assert_eq!(cusp["deformer"]["vertices"][2]["kind"], "cusp");
    let dragged = json(&[
        "deform", "handle", &file, "--at", "0", "--point", "2", "--side", "out", "--to", "30,0",
    ]);
    assert_eq!(dragged["changed"], true);
    let refused = fails(&[
        "deform", "vertex", &file, "--at", "0", "--point", "2", "--kind", "pointy",
    ]);
    assert!(
        refused.contains("auto, corner, smooth or cusp"),
        "{refused}"
    );
}
