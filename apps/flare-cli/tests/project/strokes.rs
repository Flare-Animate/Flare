//! `flare stroke` and `flare stick-figure`: the Line tool, the Pencil's modes and the figure.
//! The shaping is tested in the library; here the flags, the report and the refusals.

use super::*;

fn layers(file: &str) -> Vec<Value> {
    json(&["info", file])["scenes"][0]["layers"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

#[test]
fn modes_lists_the_four_styles_and_the_three_pencil_modes() {
    let modes = json(&["stroke", "modes"]);
    let names: Vec<&str> = modes["styles"]
        .as_array()
        .expect("styles")
        .iter()
        .filter_map(|s| s["style"].as_str())
        .collect();
    assert_eq!(names, ["straight", "smooth", "ink", "brush"]);
    assert_eq!(modes["pencil_modes"].as_array().map(Vec::len), Some(3));
}

#[test]
fn a_line_and_each_pencil_mode_draw_and_report_their_style() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    json(&["new", &file, "--width", "100", "--height", "60"]);
    for (mode, style) in [
        ("line", "straight"),
        ("straighten", "straight"),
        ("smooth", "smooth"),
        ("ink", "ink"),
    ] {
        let drawn = json(&[
            "stroke", "line", &file, "--mode", mode, "--point", "5", "5", "--point", "30", "20",
            "--point", "60", "10",
        ]);
        assert_eq!(drawn["stroke_style"], style, "{drawn}");
        assert_eq!(drawn["object_drawing"], true, "{drawn}");
    }
    let merged = json(&[
        "stroke", "line", &file, "--point", "5", "5", "--point", "30", "20", "--merge",
    ]);
    assert_eq!(merged["object_drawing"], false, "{merged}");
}

#[test]
fn a_bad_mode_a_single_point_and_a_missing_file_are_errors() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    json(&["new", &file, "--width", "100", "--height", "60"]);
    let wavy = run(&[
        "stroke", "line", &file, "--mode", "wavy", "--point", "1", "1", "--point", "9", "9",
    ]);
    assert!(!wavy.status.success());
    assert!(String::from_utf8_lossy(&wavy.stderr).contains("wavy"));
    let click = run(&["stroke", "line", &file, "--point", "1", "1"]);
    assert!(!click.status.success());
    let same = run(&[
        "stroke", "line", &file, "--point", "1", "1", "--point", "1", "1",
    ]);
    assert!(!same.status.success());
    assert_eq!(layers(&file).len(), 1, "nothing drawn");
}

#[test]
fn a_stick_figure_is_six_layers_and_a_bad_size_changes_nothing() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    json(&["new", &file, "--width", "200", "--height", "300"]);
    let before = layers(&file).len();
    let drawn = json(&["stick-figure", &file]);
    assert_eq!(drawn["layers"].as_array().map(Vec::len), Some(6), "{drawn}");
    assert_eq!(layers(&file).len(), before + 6);
    let tiny = run(&["stick-figure", &file, "--height", "1"]);
    assert!(!tiny.status.success());
    assert_eq!(layers(&file).len(), before + 6);
}

#[test]
fn a_rigged_stick_figure_is_one_layer_and_a_rig_the_project_poses() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    json(&["new", &file, "--width", "200", "--height", "300"]);
    let before = layers(&file).len();
    let drawn = json(&["stick-figure", &file, "--rig"]);
    assert_eq!(drawn["rigged"], true, "{drawn}");
    assert_eq!(drawn["bones"].as_array().map(Vec::len), Some(10));
    assert_eq!(layers(&file).len(), before + 1);
    let symbol = drawn["symbol"].as_str().expect("symbol").to_owned();
    let listed = json(&["rig", "project", "list", &file]);
    assert_eq!(listed["rigs"][0]["bones"], 10, "{listed}");
    json(&[
        "rig", "project", "set-pose", &file, "--symbol", &symbol, "--frame", "3", "--rotate",
        "2=0.5",
    ]);
    let eval = json(&[
        "rig", "project", "eval", &file, "--symbol", &symbol, "--frame", "3",
    ]);
    assert_eq!(eval["bones"].as_array().map(Vec::len), Some(10), "{eval}");
    let tiny = run(&["stick-figure", &file, "--height", "1", "--rig"]);
    assert!(!tiny.status.success());
    assert_eq!(layers(&file).len(), before + 1, "nothing changed");
}
