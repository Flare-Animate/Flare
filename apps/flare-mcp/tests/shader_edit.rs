//! Authoring a shader graph through the MCP server: the edits are tested in
//! `flare_editor::shader_edit`; here the tools, one undo step for a batch, a rendered pixel and
//! the refusals.
#![allow(clippy::expect_used)]

mod common;

use common::fixture;
use serde_json::{Value, json};

fn pixel(path: &str, x: u32, y: u32) -> [u8; 4] {
    let file = std::io::BufReader::new(std::fs::File::open(path).expect("open"));
    let mut reader = png::Decoder::new(file).read_info().expect("info");
    let mut buf = vec![0; reader.output_buffer_size().expect("size")];
    let info = reader.next_frame(&mut buf).expect("frame");
    let at = ((y * info.width + x) * 4) as usize;
    [buf[at], buf[at + 1], buf[at + 2], buf[at + 3]]
}

#[tokio::test]
async fn a_graph_is_made_described_edited_in_one_undo_step_and_renders() {
    let f = fixture(true, true).await;
    let ops = f.ok("list_shader_ops", json!({})).await;
    assert_eq!(ops["ops"].as_array().map(Vec::len), Some(12));
    let made = f.ok("create_shader_graph", json!({ "name": "tint" })).await;
    assert_eq!(made["nodes"].as_array().map(Vec::len), Some(6), "{made}");
    let after_create = f.revision().await;
    // Blue forced to full: a constant 1 into the color's blue input.
    let edited = f
        .ok(
            "edit_shader_graph",
            json!({ "name": "tint", "edits": [
                {"edit": "add_node", "op": "constant", "value": 1},
                {"edit": "connect", "node": 5, "slot": 2, "source": 6},
                {"edit": "prune"}
            ] }),
        )
        .await;
    assert_eq!(
        edited["added"].as_array().map(Vec::len),
        Some(1),
        "{edited}"
    );
    let described = f
        .ok("describe_shader_graph", json!({ "name": "tint" }))
        .await;
    let blue = described["nodes"]
        .as_array()
        .expect("nodes")
        .iter()
        .find(|n| n["op"] == "constant")
        .expect("the constant");
    assert_eq!(blue["value"], 1.0);
    let out = f
        .ok(
            "export_png",
            json!({ "frame": 0, "name": "tinted", "shaders": ["tint"] }),
        )
        .await;
    assert_eq!(
        pixel(out["path"].as_str().expect("path"), 5, 5)[2],
        255,
        "blue is full"
    );
    f.ok("undo", json!({})).await;
    assert!(
        f.revision().await > after_create,
        "an undo is a revision too"
    );
    let back = f
        .ok("describe_shader_graph", json!({ "name": "tint" }))
        .await;
    assert_eq!(back["nodes"].as_array().map(Vec::len), Some(6));
    assert!(
        !back["nodes"]
            .as_array()
            .expect("nodes")
            .iter()
            .any(|n| n["op"] == "constant"),
        "one undo took back the whole batch"
    );
}

#[tokio::test]
async fn bad_edits_are_refused_with_the_reason_and_change_nothing() {
    let f = fixture(true, true).await;
    f.ok("create_shader_graph", json!({ "name": "g" })).await;
    let revision = f.revision().await;
    let cases: Vec<(Value, &str)> = vec![
        (
            json!({ "name": "g", "edits": [{"edit": "connect", "node": 5, "slot": 0, "source": 0}] }),
            "takes a number",
        ),
        (
            json!({ "name": "g", "edits": [{"edit": "add_node", "op": "sin"}, {"edit": "connect", "node": 7, "slot": 0, "source": 7}] }),
            "loop",
        ),
        (
            json!({ "name": "g", "edits": [{"edit": "remove_node", "node": 5}] }),
            "output",
        ),
        (
            json!({ "name": "g", "edits": [{"edit": "set_value", "node": 99, "value": 1}] }),
            "no node 99",
        ),
        (
            json!({ "name": "g", "edits": [{"edit": "set_channel", "node": 1, "channel": 7}] }),
            "channel",
        ),
        (
            json!({ "name": "g", "edits": [{"edit": "explode"}] }),
            "not a shader edit",
        ),
        (json!({ "name": "g", "edits": [] }), "at least one"),
        (
            json!({ "name": "none", "edits": [{"edit": "prune"}] }),
            "not in this project",
        ),
        (
            json!({ "name": "g", "edits": vec![json!({"edit": "prune"}); 1025] }),
            "at most",
        ),
    ];
    for (args, said) in cases {
        let (failed, message) = f.tool("edit_shader_graph", args.clone()).await;
        assert!(failed, "{args}");
        assert!(message.to_string().contains(said), "{args}: {message}");
    }
    let (failed, _) = f.tool("create_shader_graph", json!({ "name": "g" })).await;
    assert!(failed, "a name the project has");
    let (failed, _) = f
        .tool("describe_shader_graph", json!({ "name": "none" }))
        .await;
    assert!(failed);
    assert_eq!(f.revision().await, revision);
}

#[tokio::test]
async fn a_read_only_server_describes_but_does_not_create_or_edit() {
    let f = fixture(false, true).await;
    assert!(f.ok("list_shader_ops", json!({})).await["ops"].is_array());
    for (tool, args) in [
        ("create_shader_graph", json!({ "name": "g" })),
        (
            "edit_shader_graph",
            json!({ "name": "g", "edits": [{"edit": "prune"}] }),
        ),
    ] {
        let (failed, _) = f.tool(tool, args).await;
        assert!(failed, "{tool}");
    }
}
