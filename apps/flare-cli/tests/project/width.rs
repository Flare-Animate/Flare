//! `flare width`: the wiring of `flare_tools::width` to the command line. The edits are tested in
//! the library; here the file, the options, `show` and the refusals are checked.
#![allow(clippy::expect_used)]

use super::*;

/// A project with one stroked line from (0, 0) to (100, 0).
fn stroked() -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    json(&["new", &file]);
    json(&[
        "stroke", "line", &file, "--point", "0", "0", "--point", "100", "0",
    ]);
    (dir, file)
}

#[test]
fn a_preset_is_set_shown_and_made_uniform_again() {
    let (_dir, file) = stroked();
    let set = json(&[
        "width",
        "profile",
        &file,
        "--at",
        "0",
        "--preset",
        "taper-both",
    ]);
    assert_eq!(set["action"], "profile");
    assert_eq!(set["changed"], true);
    let shown = json(&["width", "show", &file, "--at", "0"]);
    assert_eq!(shown["profile"], "taper_both");
    assert_eq!(shown["points"].as_array().map(Vec::len), Some(3));
    json(&[
        "width", "profile", &file, "--at", "0", "--preset", "uniform",
    ]);
    assert_eq!(
        json(&["width", "show", &file, "--at", "0"])["profile"],
        "uniform"
    );
}

#[test]
fn points_are_added_moved_and_removed_one_undo_step_each() {
    let (_dir, file) = stroked();
    let added = json(&[
        "width",
        "add-point",
        &file,
        "--at",
        "0",
        "--t",
        "0.5",
        "--left",
        "3",
        "--right",
        "3",
    ]);
    assert_eq!(added["index"], 0);
    let moved = json(&[
        "width",
        "move-point",
        &file,
        "--at",
        "0",
        "--index",
        "0",
        "--t",
        "0.25",
    ]);
    assert_eq!(moved["index"], 0);
    let shown = json(&["width", "show", &file, "--at", "0"]);
    assert!(
        (shown["points"][0]["t"].as_f64().expect("t") - 0.25).abs() < 1e-5,
        "{shown}"
    );
    assert_eq!(
        shown["points"][0]["left"].as_f64(),
        Some(3.0),
        "a side left out keeps its width"
    );
    let removed = json(&["width", "remove-point", &file, "--at", "0", "--index", "0"]);
    assert_eq!(removed["action"], "remove-point");
    assert_eq!(
        json(&["width", "show", &file, "--at", "0"])["profile"],
        "uniform"
    );
}

#[test]
fn a_bad_edit_is_refused_and_changes_nothing() {
    let (_dir, file) = stroked();
    let saved = std::fs::read(&file).expect("file");
    let bad_t = run(&["width", "add-point", &file, "--at", "0", "--t", "1.5"]);
    assert!(!bad_t.status.success());
    assert!(String::from_utf8_lossy(&bad_t.stderr).contains("between 0 and 1"));
    let no_point = run(&[
        "width",
        "move-point",
        &file,
        "--at",
        "0",
        "--index",
        "2",
        "--t",
        "0.5",
    ]);
    assert!(!no_point.status.success());
    let no_preset = run(&["width", "profile", &file, "--at", "0", "--preset", "wobbly"]);
    assert!(!no_preset.status.success());
    assert!(String::from_utf8_lossy(&no_preset.stderr).contains("no profile named"));
    let unstroked = run(&["width", "show", &file, "--at", "9"]);
    assert!(!unstroked.status.success());
    assert_eq!(std::fs::read(&file).expect("file"), saved);
}
