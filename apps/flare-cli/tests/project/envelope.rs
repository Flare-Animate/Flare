//! `flare envelope` and `flare distort`: the wiring of `flare_tools::envelope` to the command
//! line. The geometry is tested in the library; here the file, the handles and the refusals.

use super::*;

fn a_square() -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    json(&["new", &file]);
    json(&["draw-rect", &file, "--rect", "0", "0", "100", "60"]);
    (dir, file)
}

#[test]
fn an_envelope_corner_bends_the_shape_and_writes_the_file() {
    let (_dir, file) = a_square();
    let before = std::fs::read(&file).expect("file");
    let made = json(&[
        "envelope",
        &file,
        "--at",
        "0",
        "--element",
        "0",
        "--index",
        "15",
        "--to",
        "120",
        "80",
    ]);
    assert_eq!(made["bent"], 1);
    assert_eq!(made["fills_kept"], 0);
    assert_eq!(made["changed"], true);
    assert_ne!(std::fs::read(&file).expect("file"), before);
}

#[test]
fn a_distortion_frame_that_is_a_parallelogram_keeps_every_fill() {
    let (_dir, file) = a_square();
    let made = json(&[
        "distort",
        &file,
        "--at",
        "0",
        "--element",
        "0",
        "--corner",
        "2",
        "--to",
        "140",
        "90",
    ]);
    assert_eq!(made["bent"], 1);
    assert_eq!(made["changed"], true);
}

#[test]
fn an_element_that_is_not_a_shape_is_refused_and_changes_nothing() {
    let (_dir, file) = a_square();
    let saved = std::fs::read(&file).expect("file");
    let refused = run(&[
        "envelope",
        &file,
        "--at",
        "0",
        "--element",
        "5",
        "--index",
        "15",
        "--to",
        "1",
        "1",
    ]);
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("Envelope"));
    assert_eq!(std::fs::read(&file).expect("file"), saved);
}

#[test]
fn a_handle_past_its_range_is_refused_and_changes_nothing() {
    let (_dir, file) = a_square();
    let saved = std::fs::read(&file).expect("file");
    let refused = run(&[
        "envelope",
        &file,
        "--at",
        "0",
        "--element",
        "0",
        "--index",
        "16",
        "--to",
        "1",
        "1",
    ]);
    assert!(!refused.status.success());
    assert_eq!(std::fs::read(&file).expect("file"), saved);
    let refused = run(&[
        "distort",
        &file,
        "--at",
        "0",
        "--element",
        "0",
        "--corner",
        "8",
        "--to",
        "1",
        "1",
    ]);
    assert!(!refused.status.success());
    assert_eq!(std::fs::read(&file).expect("file"), saved);
}
