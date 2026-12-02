use super::*;

fn marks(file: &str) -> serde_json::Value {
    json(&["info", file])["scenes"][0]["layers"][0]["marks"].clone()
}

#[test]
fn keyframes_are_marked_by_name_or_hex_shown_by_info_and_taken_off_with_none() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    json(&["new", &file, "--width", "20", "--height", "20"]);
    json(&[
        "draw-rect",
        &file,
        "--rect",
        "0",
        "0",
        "5",
        "5",
        "--duration",
        "10",
    ]);
    json(&["frame", "insert-keyframe", &file, "--at", "4"]);
    assert_eq!(marks(&file), serde_json::json!([]));
    let out = json(&[
        "frame",
        "mark-keyframe",
        &file,
        "--at",
        "6",
        "--mark",
        "Red",
    ]);
    assert_eq!(out["keyframes"], 1);
    assert_eq!(
        marks(&file),
        serde_json::json!([{ "frame": 4, "mark": "red" }])
    );
    json(&[
        "frame",
        "mark-keyframe",
        &file,
        "--at",
        "0",
        "--to",
        "9",
        "--mark",
        "#102030",
    ]);
    assert_eq!(
        marks(&file),
        serde_json::json!([
            { "frame": 0, "mark": "#102030" },
            { "frame": 4, "mark": "#102030" },
        ])
    );
    json(&[
        "frame",
        "mark-keyframe",
        &file,
        "--at",
        "0",
        "--mark",
        "none",
    ]);
    assert_eq!(
        marks(&file),
        serde_json::json!([{ "frame": 4, "mark": "#102030" }])
    );
}

#[test]
fn a_mark_that_is_not_one_no_mark_or_no_keyframe_is_refused_without_writing() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    json(&["new", &file, "--width", "20", "--height", "20"]);
    json(&[
        "draw-rect",
        &file,
        "--rect",
        "0",
        "0",
        "5",
        "5",
        "--duration",
        "4",
    ]);
    let before = std::fs::read(&file).expect("read");
    for (args, says) in [
        (vec!["--at", "0", "--mark", "mauve"], "not a keyframe mark"),
        (vec!["--at", "0"], "--mark"),
        (vec!["--at", "30", "--mark", "red"], "no keyframe"),
        (vec!["--at", "0", "--mark", "none"], "no keyframe"),
    ] {
        let mut all = vec!["frame", "mark-keyframe", file.as_str()];
        all.extend(args);
        let out = run(&all);
        assert!(!out.status.success(), "{all:?}");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains(says), "{all:?}: {stderr}");
    }
    assert_eq!(
        std::fs::read(&file).expect("read"),
        before,
        "nothing written"
    );
}
