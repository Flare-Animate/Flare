//! `flare shader new|ops|show|edit`: authoring a shader graph from the command line. The edits are
//! tested in `flare_editor::shader_edit`; here the flags, the report, a rendered pixel and the
//! refusals.

use super::*;

fn project(dir: &tempfile::TempDir) -> String {
    let file = path(dir.path());
    json(&[
        "new",
        &file,
        "--width",
        "8",
        "--height",
        "8",
        "--background",
        "808080",
    ]);
    file
}

fn nodes(file: &str, name: &str) -> usize {
    json(&["shader", "show", file, name])["nodes"]
        .as_array()
        .map_or(0, Vec::len)
}

#[test]
fn ops_lists_every_kind_of_node_with_its_inputs() {
    let ops = json(&["shader", "ops"]);
    let list = ops["ops"].as_array().expect("ops");
    assert_eq!(list.len(), 12);
    let color = list.iter().find(|o| o["op"] == "color").expect("color");
    assert_eq!(
        color["inputs"],
        serde_json::json!(["number", "number", "number", "number"])
    );
    assert_eq!(color["gives"], "color");
}

#[test]
fn a_new_graph_is_edited_in_one_batch_and_renders() {
    let dir = tempfile::tempdir().expect("dir");
    let file = project(&dir);
    let made = json(&["shader", "new", &file, "tint"]);
    assert_eq!(made["created"], "tint", "{made}");
    assert_eq!(made["nodes"].as_array().map(Vec::len), Some(6));
    // Make the red channel a constant 1: a constant (6), connected to the color's red input (5).
    let edited = json(&[
        "shader",
        "edit",
        &file,
        "tint",
        "--edit",
        r#"{"edit":"add_node","op":"constant","value":1}"#,
        "--edit",
        r#"{"edit":"connect","node":5,"slot":0,"source":6}"#,
        "--edit",
        r#"{"edit":"prune"}"#,
    ]);
    assert_eq!(edited["name"], "tint", "{edited}");
    assert_eq!(edited["added"].as_array().map(Vec::len), Some(1));
    assert!(edited["renumbered"].as_u64().is_some());
    // The red channel node is no longer read, so prune took it out.
    assert_eq!(nodes(&file, "tint"), 6, "{edited}");
    let out = dir.path().join("out.png").to_string_lossy().into_owned();
    json(&["shader", "render", &file, &out, "--shader", "tint"]);
    let image = read_png(&out);
    assert_eq!(
        pixel(&image, 3, 3),
        [255, 128, 128, 255],
        "red forced to full over grey"
    );
}

#[test]
fn edits_come_from_a_file_too_and_a_later_node_may_feed_an_earlier_one() {
    let dir = tempfile::tempdir().expect("dir");
    let file = project(&dir);
    json(&["shader", "new", &file, "wave"]);
    let list = dir.path().join("edits.json");
    std::fs::write(
        &list,
        r#"[{"edit":"add_node","op":"uv_x"},
            {"edit":"add_node","op":"sin","inputs":[6]},
            {"edit":"connect","node":5,"slot":1,"source":7}]"#,
    )
    .expect("write");
    let edited = json(&[
        "shader",
        "edit",
        &file,
        "wave",
        "--file",
        &list.to_string_lossy(),
    ]);
    assert_eq!(
        edited["added"].as_array().map(Vec::len),
        Some(2),
        "{edited}"
    );
    let out = edited["output"].as_u64().expect("output");
    assert_eq!(
        out as usize,
        nodes(&file, "wave") - 1,
        "the color is last again"
    );
}

#[test]
fn bad_edits_are_refused_with_the_reason_and_the_project_is_untouched() {
    let dir = tempfile::tempdir().expect("dir");
    let file = project(&dir);
    json(&["shader", "new", &file, "g"]);
    let before = std::fs::read(&file).expect("read");
    let cases: [(&[&str], &str); 9] = [
        (
            &[
                "--edit",
                r#"{"edit":"connect","node":5,"slot":0,"source":0}"#,
            ],
            "takes a number",
        ),
        (
            &[
                "--edit",
                r#"{"edit":"connect","node":0,"slot":0,"source":5}"#,
            ],
            "no input 0",
        ),
        (
            &[
                "--edit",
                r#"{"edit":"add_node","op":"sin"}"#,
                "--edit",
                r#"{"edit":"connect","node":7,"slot":0,"source":7}"#,
            ],
            "loop",
        ),
        (&["--edit", r#"{"edit":"remove_node","node":5}"#], "output"),
        (
            &["--edit", r#"{"edit":"set_value","node":1,"value":2}"#],
            "not a constant",
        ),
        (
            &["--edit", r#"{"edit":"set_channel","node":1,"channel":9}"#],
            "channel",
        ),
        (&["--edit", r#"{"edit":"explode"}"#], "not a shader edit"),
        (
            &["--edit", r#"{"edit":"add_node","op":"blur"}"#],
            "not a shader edit",
        ),
        (&[], "at least one"),
    ];
    for (args, said) in cases {
        let mut all = vec!["shader", "edit", file.as_str(), "g"];
        all.extend(args);
        let result = run(&all);
        assert!(!result.status.success(), "{args:?}");
        let text = String::from_utf8_lossy(&result.stderr);
        assert!(text.contains(said), "{args:?}: {text}");
    }
    let missing = run(&[
        "shader",
        "edit",
        &file,
        "nope",
        "--edit",
        r#"{"edit":"prune"}"#,
    ]);
    assert!(!missing.status.success());
    let again = run(&["shader", "new", &file, "g"]);
    assert!(!again.status.success(), "a name the project has");
    let show = run(&["shader", "show", &file, "nope"]);
    assert!(!show.status.success());
    assert_eq!(std::fs::read(&file).expect("read"), before);
}
