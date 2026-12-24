//! `flare smooth`: the wiring of `flare_tools::smooth` to the command line. The curve fitting is
//! tested in the library; here the file, the options and the refusals are checked.

use super::*;

fn a_square() -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    json(&["new", &file]);
    json(&["draw-rect", &file, "--rect", "0", "0", "10", "10"]);
    (dir, file)
}

#[test]
fn a_shape_is_smoothed_and_the_file_is_written() {
    let (_dir, file) = a_square();
    let before = std::fs::read(&file).expect("file");
    let made = json(&["smooth", &file, "--at", "0", "--element", "0"]);
    assert_eq!(made["smoothed"], 1);
    assert_eq!(made["changed"], true);
    assert_ne!(std::fs::read(&file).expect("file"), before);
}

#[test]
fn an_element_that_is_not_a_shape_is_refused_and_changes_nothing() {
    let (_dir, file) = a_square();
    let saved = std::fs::read(&file).expect("file");
    let refused = run(&["smooth", &file, "--at", "0", "--element", "5"]);
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("no shape among those elements"));
    assert_eq!(std::fs::read(&file).expect("file"), saved);
}
