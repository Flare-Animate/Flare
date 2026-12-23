//! `flare combine`: the wiring of `flare_tools::combine` to the command line. The overlay is tested
//! in the library; here the file, the options and the refusals are checked.

use super::*;

fn two_squares() -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    json(&["new", &file]);
    json(&["draw-rect", &file, "--rect", "0", "0", "10", "10"]);
    json(&["draw-rect", &file, "--rect", "5", "0", "10", "10"]);
    (dir, file)
}

#[test]
fn a_union_of_two_squares_is_one_shape_and_is_written() {
    let (_dir, file) = two_squares();
    let made = json(&[
        "combine",
        &file,
        "--op",
        "union",
        "--at",
        "0",
        "--element",
        "0",
        "--element",
        "1",
    ]);
    assert_eq!(made["op"], "union");
    assert_eq!(made["changed"], true);
    let again = run(&[
        "combine",
        &file,
        "--op",
        "union",
        "--at",
        "0",
        "--element",
        "0",
    ]);
    assert!(!again.status.success(), "one shape is not a combine");
}

#[test]
fn an_unknown_operation_is_refused_and_changes_nothing() {
    let (_dir, file) = two_squares();
    let saved = std::fs::read(&file).expect("file");
    let refused = run(&[
        "combine",
        &file,
        "--op",
        "merge",
        "--at",
        "0",
        "--element",
        "0",
        "--element",
        "1",
    ]);
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("unknown operation"));
    assert_eq!(std::fs::read(&file).expect("file"), saved);
}
