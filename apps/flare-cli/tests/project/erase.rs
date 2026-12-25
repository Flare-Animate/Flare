//! `flare erase`: the wiring of `flare_tools::eraser::plan` to the command line. The modes are
//! tested in the library; here the file, the options and the refusals are checked.

use super::*;

fn shapes(file: &str) -> usize {
    let info = json(&["info", file]);
    info["scenes"][0]["layers"]
        .as_array()
        .expect("layers")
        .iter()
        .map(|l| l["elements"].as_u64().unwrap_or(0) as usize)
        .sum()
}

#[test]
fn erasing_cuts_a_square_and_faucet_deletes_whole() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    json(&["new", &file]);
    json(&[
        "draw-rect",
        &file,
        "--rect",
        "0",
        "0",
        "40",
        "40",
        "--merge",
    ]);
    json(&[
        "draw-rect",
        &file,
        "--rect",
        "100",
        "0",
        "40",
        "40",
        "--merge",
    ]);
    let cut = json(&[
        "erase", &file, "--shape", "square", "--mode", "fills", "--point", "20", "20", "--size",
        "10",
    ]);
    assert_eq!(cut["erased"], true);
    assert_eq!(shapes(&file), 2, "a hole in the first, the second whole");
    json(&["erase", &file, "--faucet", "--point", "120", "20"]);
    assert_eq!(shapes(&file), 1, "faucet took the second whole");
}

#[test]
fn nothing_erased_or_a_wrong_request_is_refused_and_changes_nothing() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    json(&["new", &file]);
    json(&[
        "draw-rect",
        &file,
        "--rect",
        "0",
        "0",
        "40",
        "40",
        "--merge",
    ]);
    let saved = std::fs::read(&file).expect("file");
    let refused = |args: &[&str], says: &str| {
        let out = run(&[&["erase", &file][..], args].concat());
        assert!(!out.status.success(), "{args:?}");
        let text = String::from_utf8_lossy(&out.stderr);
        assert!(text.contains(says), "{args:?}: {text}");
    };
    refused(&["--point", "400", "400"], "nothing is erased");
    refused(&["--mode", "sparkles", "--point", "0", "0"], "no mode");
    refused(&["--shape", "star", "--point", "0", "0"], "no shape");
    refused(&["--point", "0", "0", "--size", "0"], "size");
    refused(
        &["--mode", "selected-fills", "--point", "0", "0"],
        "selected",
    );
    assert_eq!(std::fs::read(&file).expect("file"), saved);
}
