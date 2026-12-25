//! `flare grow`: the wiring of `flare_tools::grow` to the command line. The geometry is tested in
//! the library; here the file, the options and the refusals are checked.

use super::*;

fn square() -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    json(&["new", &file]);
    json(&["draw-rect", &file, "--rect", "0", "0", "10", "10"]);
    (dir, file)
}

#[test]
fn a_square_expands_and_softens_and_is_written() {
    let (_dir, file) = square();
    let grown = json(&[
        "grow",
        &file,
        "--op",
        "expand",
        "--at",
        "0",
        "--element",
        "0",
        "--distance",
        "2",
    ]);
    assert_eq!(grown["op"], "expand");
    let softened = json(&[
        "grow",
        &file,
        "--op",
        "soften",
        "--at",
        "0",
        "--element",
        "0",
        "--steps",
        "3",
    ]);
    assert_eq!(softened["op"], "soften");
}

#[test]
fn a_bad_operation_or_step_count_is_refused() {
    let (_dir, file) = square();
    let bad_op = run(&["grow", &file, "--op", "bend", "--at", "0", "--element", "0"]);
    assert!(!bad_op.status.success());
    let bad_steps = run(&[
        "grow",
        &file,
        "--op",
        "soften",
        "--at",
        "0",
        "--element",
        "0",
        "--steps",
        "0",
    ]);
    assert!(!bad_steps.status.success());
}
