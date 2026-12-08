//! `flare move-corner`: the wiring of `flare_tools::reshape` to the command line. The geometry is
//! tested in the library; here the file, the options, joined lines and the refusals.

use super::*;

fn two_joined_lines(file: &str, merge: bool) {
    json(&["new", file]);
    for points in [["100", "0", "100", "100"], ["100", "100", "150", "150"]] {
        let mut args = vec![
            "stroke", "line", file, "--point", points[0], points[1], "--point", points[2],
            points[3],
        ];
        if merge {
            args.push("--merge");
        }
        json(&args);
    }
}

#[test]
fn moving_where_two_merged_lines_meet_moves_both_and_writes_the_project() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    two_joined_lines(&file, true);
    let plan = json(&[
        "move-corner",
        &file,
        "--from",
        "101",
        "101",
        "--to",
        "130",
        "90",
        "--dry-run",
    ]);
    assert_eq!(plan["moved"], false);
    assert_eq!(plan["corner"]["point"], serde_json::json!([100.0, 100.0]));
    assert_eq!(
        plan["corner"]["joined"].as_array().map(Vec::len),
        Some(2),
        "{plan}"
    );
    let saved = std::fs::read(&file).expect("file");
    let moved = json(&[
        "move-corner",
        &file,
        "--from",
        "101",
        "101",
        "--to",
        "130",
        "90",
    ]);
    assert_eq!(moved["moved"], true);
    assert_ne!(std::fs::read(&file).expect("file"), saved);
    // Both ends are at the new place now, still joined, and nothing is left at the old one.
    let there = json(&[
        "move-corner",
        &file,
        "--from",
        "130",
        "90",
        "--to",
        "0",
        "0",
        "--dry-run",
    ]);
    assert_eq!(there["corner"]["joined"].as_array().map(Vec::len), Some(2));
    let gone = run(&[
        "move-corner",
        &file,
        "--from",
        "100",
        "100",
        "--to",
        "0",
        "0",
        "--tolerance",
        "2",
        "--dry-run",
    ]);
    assert!(!gone.status.success());
}

#[test]
fn objects_a_miss_and_bad_numbers_are_refused_and_change_nothing() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    two_joined_lines(&file, false);
    let saved = std::fs::read(&file).expect("file");
    let object = run(&[
        "move-corner",
        &file,
        "--from",
        "100",
        "100",
        "--to",
        "0",
        "0",
    ]);
    assert!(
        !object.status.success(),
        "drawing objects move by their points"
    );
    assert!(String::from_utf8_lossy(&object.stderr).contains("no merged line or shape"));
    let miss = run(&[
        "move-corner",
        &file,
        "--from",
        "400",
        "400",
        "--to",
        "0",
        "0",
    ]);
    assert!(!miss.status.success());
    let bad = run(&["move-corner", &file, "--from", "nan", "0", "--to", "0", "0"]);
    assert!(!bad.status.success());
    assert_eq!(std::fs::read(&file).expect("file"), saved);
}
