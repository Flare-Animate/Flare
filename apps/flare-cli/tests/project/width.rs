//! `flare width`: the wiring of `flare_tools::width` to the command line. The edits are tested in
//! the library; here the file, the options, `show` and the refusals are checked.
#![allow(clippy::expect_used)]

use super::*;

/// The stderr of a command that must fail.
fn json_error(args: &[&str]) -> String {
    let output = run(args);
    assert!(!output.status.success(), "expected a refusal: {args:?}");
    String::from_utf8_lossy(&output.stderr).into_owned()
}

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

#[test]
fn a_profile_saved_by_name_is_kept_in_the_settings_and_given_to_another_stroke() {
    let (_dir, file) = stroked();
    json(&["width", "profile", &file, "--at", "0", "--preset", "bulge"]);
    let saved = json(&[
        "width",
        "save-profile",
        &file,
        "--at",
        "0",
        "--name",
        "  Puffy  ",
    ]);
    assert_eq!(saved["saved"], "Puffy", "{saved}");
    assert_eq!(saved["points"], 3, "{saved}");
    let listed = json(&["width", "saved"]);
    assert_eq!(listed["saved_profiles"][0]["name"], "Puffy", "{listed}");
    // A second stroke, uniform, takes the saved profile: the same points as the first.
    let other = tempfile::tempdir().expect("dir");
    let second = path(other.path());
    json(&["new", &second]);
    json(&[
        "stroke", "line", &second, "--point", "0", "0", "--point", "100", "0",
    ]);
    let set = json(&["width", "profile", &second, "--at", "0", "--saved", "Puffy"]);
    assert_eq!(set["changed"], true, "{set}");
    let shown = json(&["width", "show", &second, "--at", "0"]);
    assert_eq!(
        shown["profile"], "bulge",
        "the saved profile matches the preset it was made from: {shown}"
    );
    let gone = json(&["width", "forget-profile", "Puffy"]);
    assert_eq!(gone["saved_profiles"], 0, "{gone}");
}

#[test]
fn a_saved_profile_is_refused_when_missing_empty_or_the_stroke_has_none() {
    let (_dir, file) = stroked();
    let missing = json_error(&["width", "profile", &file, "--at", "0", "--saved", "Nope"]);
    assert!(
        missing.contains("no saved profile named 'Nope'"),
        "{missing}"
    );
    let no_profile = json_error(&[
        "width",
        "save-profile",
        &file,
        "--at",
        "0",
        "--name",
        "Plain",
    ]);
    assert!(
        no_profile.contains("no width profile to save"),
        "{no_profile}"
    );
    json(&["width", "profile", &file, "--at", "0", "--preset", "pinch"]);
    let blank = json_error(&["width", "save-profile", &file, "--at", "0", "--name", "   "]);
    assert!(blank.contains("needs a name"), "{blank}");
    let both = json_error(&[
        "width", "profile", &file, "--at", "0", "--preset", "pinch", "--saved", "x",
    ]);
    assert!(
        both.contains("cannot be used with") || both.contains("conflict"),
        "{both}"
    );
}
