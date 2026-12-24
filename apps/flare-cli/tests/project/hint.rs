//! `flare hint`: the wiring of `flare_tools::hints` to the command line. The edits are tested in the
//! library; here the file, the letters, `show`, and the refusals are checked.
#![allow(clippy::expect_used)]

use super::*;

/// A project with a shape tween from a 10-unit square at the origin (frames 0 to 3) to one at
/// x = 50 (frame 4).
fn tweened() -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    json(&["new", &file]);
    json(&[
        "draw-rect",
        &file,
        "--rect",
        "0",
        "0",
        "10",
        "10",
        "--duration",
        "4",
    ]);
    json(&[
        "draw-rect",
        &file,
        "--rect",
        "50",
        "0",
        "10",
        "10",
        "--start",
        "4",
    ]);
    json(&["frame", "shape-tween", &file, "--at", "0"]);
    (dir, file)
}

#[test]
fn a_hint_is_added_moved_listed_and_removed() {
    let (_dir, file) = tweened();
    let added = json(&["hint", "add", &file, "--at", "0"]);
    assert_eq!(added["action"], "add", "{added}");
    assert_eq!(added["hints"], 1);
    let shown = json(&["hint", "show", &file, "--at", "0"]);
    assert_eq!(shown["side"], "start");
    assert_eq!(shown["hints"][0]["letter"], "a");
    assert_eq!(shown["hints"][0]["start_placed"], false, "{shown}");
    // Dropped near the bottom edge of the start square, it lands on that edge.
    json(&[
        "hint", "move", &file, "--at", "0", "--letter", "a", "--side", "start", "--x", "3", "--y",
        "-2",
    ]);
    let moved = json(&["hint", "show", &file, "--at", "0"]);
    assert_eq!(moved["hints"][0]["start_placed"], true, "{moved}");
    let from_end = json(&["hint", "show", &file, "--at", "4"]);
    assert_eq!(
        from_end["side"], "end",
        "the keyframe it ends on: {from_end}"
    );
    json(&["hint", "remove", &file, "--at", "0", "--letter", "a"]);
    assert_eq!(
        json(&["hint", "show", &file, "--at", "0"])["hints"]
            .as_array()
            .map(Vec::len),
        Some(0)
    );
}

#[test]
fn clear_takes_them_all_and_a_bad_letter_or_frame_is_refused() {
    let (_dir, file) = tweened();
    json(&["hint", "add", &file, "--at", "0"]);
    json(&["hint", "add", &file, "--at", "0"]);
    assert_eq!(json(&["hint", "clear", &file, "--at", "0"])["hints"], 0);
    let refused = run(&["hint", "remove", &file, "--at", "0", "--letter", "q"]);
    assert!(!refused.status.success());
    let refused = run(&["hint", "add", &file, "--at", "5"]);
    assert!(!refused.status.success(), "no shape tween at frame 5");
}
