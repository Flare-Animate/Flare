//! `flare warp`: the wiring of `flare_tools::warp` to the command line. The pins are tested in the
//! library; here the file, the options and the refusals are checked.

use super::*;

fn drawn() -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    json(&["new", &file]);
    json(&["draw-rect", &file, "--rect", "0", "0", "100", "100"]);
    (dir, file)
}

#[test]
fn pins_are_placed_dragged_and_removed_on_the_rectangle() {
    let (_dir, file) = drawn();
    let placed = json(&["warp", "add-pin", &file, "--at", "0", "--point", "50", "50"]);
    assert_eq!(placed["action"], "add-pin");
    assert_eq!(placed["changed"], true);
    let moved = json(&[
        "warp", "move-pin", &file, "--at", "0", "--pin", "0", "--to", "60", "40",
    ]);
    assert_eq!(moved["action"], "move-pin");
    let removed = json(&["warp", "remove-pin", &file, "--at", "0", "--pin", "0"]);
    assert_eq!(removed["action"], "remove-pin");
}

#[test]
fn a_pin_that_is_not_there_or_too_far_out_is_refused_and_changes_nothing() {
    let (_dir, file) = drawn();
    let saved = std::fs::read(&file).expect("file");
    let far = run(&[
        "warp", "add-pin", &file, "--at", "0", "--point", "900", "900",
    ]);
    assert!(!far.status.success());
    assert!(String::from_utf8_lossy(&far.stderr).contains("within one element's size"));
    let missing = run(&[
        "warp", "move-pin", &file, "--at", "0", "--pin", "2", "--to", "1", "1",
    ]);
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("no pin 2"));
    let no_element = run(&["warp", "add-pin", &file, "--at", "9", "--point", "5", "5"]);
    assert!(!no_element.status.success());
    assert_eq!(std::fs::read(&file).expect("file"), saved);
}
