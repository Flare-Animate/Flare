//! A layer's effect graph through the MCP server: built, read, drawn and undone, and every
//! mistake refused without a change.
#![allow(clippy::expect_used)]

mod common;

use common::fixture;
use serde_json::{Value, json};

#[tokio::test]
async fn an_effect_graph_is_built_read_and_undone_one_step_at_a_time() {
    let f = fixture(true, true).await;
    let kinds = f.ok("list_effect_kinds", json!({})).await;
    assert!(
        kinds
            .as_array()
            .expect("kinds")
            .iter()
            .any(|k| k["kind"] == "snow" && k["animated"] == true)
    );
    assert_eq!(f.ok("get_effects", json!({})).await["effects"], Value::Null);

    let before = f.revision().await;
    let added = f
        .ok(
            "add_effect",
            json!({ "kind": "drop-shadow", "settings": { "distance": "8", "color": "FF000080" } }),
        )
        .await;
    assert_eq!(added["node"], 3);
    assert_eq!(added["changed"], true);
    assert_eq!(f.revision().await, before + 1, "one step");
    assert_eq!(
        added["effects"]["nodes"][2]["settings"]["color"],
        "#FF000080"
    );

    f.ok("add_effect", json!({ "kind": "over" })).await;
    f.ok(
        "connect_effects",
        json!({ "from": 1, "to": 4, "input": "over" }),
    )
    .await;
    f.ok("disconnect_effect", json!({ "to": 4, "input": 0 }))
        .await;
    f.ok(
        "move_effect_node",
        json!({ "node": 4, "x": 10.0, "y": -20.0 }),
    )
    .await;
    let set = f
        .ok(
            "set_effect_settings",
            json!({ "node": 3, "settings": { "blur": "0", "opacity": "100" } }),
        )
        .await;
    assert_eq!(set["effects"]["nodes"][2]["settings"]["blur"], 0.0);
    let removed = f.ok("remove_effect", json!({ "node": 3 })).await;
    assert_eq!(removed["effects"]["order"], json!([1, 4, 2]));
    let layers = f.ok("get_info", json!({})).await["scenes"][0]["layers"].clone();
    assert_eq!(layers[0]["effects"], true);

    let cleared = f.ok("clear_effects", json!({})).await;
    assert_eq!(cleared["effects"], Value::Null);
    let again = f.ok("clear_effects", json!({})).await;
    assert_eq!(again["changed"], false, "nothing left: no step");
    f.ok("undo", json!({})).await;
    assert_ne!(f.ok("get_effects", json!({})).await["effects"], Value::Null);
}

#[tokio::test]
async fn mistakes_are_refused_and_change_nothing() {
    let f = fixture(true, false).await;
    f.ok("add_effect", json!({ "kind": "blur" })).await;
    let rev = f.revision().await;
    for (tool, args, said) in [
        ("add_effect", json!({ "kind": "sparkle" }), "unknown effect"),
        (
            "add_effect",
            json!({ "kind": "glow", "settings": { "radius": "-3" } }),
            "radius",
        ),
        (
            "set_effect_settings",
            json!({ "node": 3, "settings": { "glitter": "1" } }),
            "no setting",
        ),
        ("connect_effects", json!({ "from": 3, "to": 3 }), "loop"),
        ("connect_effects", json!({ "from": 2, "to": 3 }), "Output"),
        (
            "remove_effect",
            json!({ "node": 2 }),
            "cannot be added or removed",
        ),
        (
            "disconnect_effect",
            json!({ "to": 3, "input": "under" }),
            "inputs are in",
        ),
        ("remove_effect", json!({ "node": 0 }), "not a node number"),
    ] {
        let (failed, body) = f.tool(tool, args.clone()).await;
        assert!(failed, "{tool} {args} was accepted");
        assert!(body.to_string().contains(said), "{tool}: {body}");
    }
    assert_eq!(f.revision().await, rev);
}

#[tokio::test]
async fn editing_effects_needs_write_access_but_reading_does_not() {
    let f = fixture(false, false).await;
    assert_eq!(f.ok("get_effects", json!({})).await["effects"], Value::Null);
    let (failed, body) = f.tool("add_effect", json!({ "kind": "glow" })).await;
    assert!(failed, "{body}");
}

#[tokio::test]
async fn an_effect_setting_is_keyed_and_unkeyed() {
    let f = fixture(true, true).await;
    f.ok("add_effect", json!({ "kind": "blur" })).await;
    f.ok(
        "set_effect_keys",
        json!({ "node": 3, "frame": 0, "settings": { "radius": "0" } }),
    )
    .await;
    let keyed = f
        .ok(
            "set_effect_keys",
            json!({ "node": 3, "frame": 12, "settings": { "radius": "20" } }),
        )
        .await;
    assert_eq!(keyed["effects"]["animated"], true);
    assert_eq!(
        keyed["effects"]["nodes"][2]["keys"]["radius"][1],
        json!({ "frame": 12, "value": 20.0 })
    );
    let unkeyed = f
        .ok(
            "remove_effect_key",
            json!({ "node": 3, "frame": 12, "setting": "radius" }),
        )
        .await;
    assert_eq!(
        unkeyed["effects"]["nodes"][2]["keys"]["radius"]
            .as_array()
            .map(Vec::len),
        Some(1)
    );
    let (is_error, _) = f
        .tool(
            "remove_effect_key",
            json!({ "node": 3, "frame": 5, "setting": "radius" }),
        )
        .await;
    assert!(is_error, "no key there");
}

#[tokio::test]
async fn a_layer_is_muted_and_made_solo() {
    let f = fixture(true, true).await;
    f.ok(
        "set_layer_sound_and_solo",
        json!({ "muted": true, "solo": true }),
    )
    .await;
    let layer = f.ok("get_info", json!({})).await["scenes"][0]["layers"][0].clone();
    assert_eq!(layer["muted"], true);
    assert_eq!(layer["solo"], true);
    let (is_error, _) = f.tool("set_layer_sound_and_solo", json!({})).await;
    assert!(is_error, "nothing asked");
}
