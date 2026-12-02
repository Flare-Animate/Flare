//! Color Effect through the MCP server: set on keyframes, blended by a tween, read back.
#![allow(clippy::expect_used)]

mod common;

use common::fixture;
use serde_json::json;

#[tokio::test]
async fn a_fade_is_set_on_a_keyframe_and_the_tween_blends_it() {
    let f = fixture(true, false).await;
    let sym = f
        .ok(
            "add_symbol",
            json!({ "name": "Ball", "width": 10.0, "height": 10.0, "color": "ff0000" }),
        )
        .await["symbol"]
        .as_str()
        .expect("id")
        .to_string();
    f.ok(
        "place_instance",
        json!({ "symbol": sym, "start": 0, "duration": 4, "tween": true }),
    )
    .await;
    f.ok(
        "place_instance",
        json!({ "symbol": sym, "start": 4, "duration": 1 }),
    )
    .await;
    let before = f.revision().await;
    let set = f
        .ok(
            "set_color_effect",
            json!({ "at": 4, "style": "alpha", "amount": 0.0 }),
        )
        .await;
    assert_eq!(
        set["color_effect"],
        json!({ "style": "alpha", "percent": 0.0 })
    );
    assert_eq!(f.revision().await, before + 1, "one undo step");
    let half = f.ok("evaluate_frame", json!({ "frame": 2 })).await;
    assert_eq!(half["placed"][0]["color"]["multiply"][3], 0.5, "{half}");
    let read = f.ok("get_color_effect", json!({ "at": 4 })).await;
    assert_eq!(read["color_effect"]["style"], "alpha");
    let tint = f
        .ok(
            "set_color_effect",
            json!({ "at": 0, "style": "tint", "amount": 40, "color": "#00ff00" }),
        )
        .await;
    assert_eq!(tint["color_effect"]["color"], "#00ff00");
    // Setting the same again is no change.
    let same = f
        .ok(
            "set_color_effect",
            json!({ "at": 0, "style": "tint", "amount": 40, "color": "00FF00" }),
        )
        .await;
    assert_eq!(same["unchanged"], true);
}

#[tokio::test]
async fn refusals_name_what_is_wrong_and_change_nothing() {
    let f = fixture(true, false).await;
    let sym = f.ok("add_symbol", json!({ "name": "Ball" })).await["symbol"]
        .as_str()
        .expect("id")
        .to_string();
    f.ok(
        "place_instance",
        json!({ "symbol": sym, "start": 0, "duration": 2 }),
    )
    .await;
    let rev = f.revision().await;
    for (args, says) in [
        (json!({ "at": 0, "style": "tint", "amount": 50 }), "a color"),
        (
            json!({ "at": 0, "style": "brightness", "amount": -150 }),
            "brightness",
        ),
        (json!({ "at": 0, "style": "glow" }), "glow"),
        (
            json!({ "at": 7, "style": "alpha", "amount": 20 }),
            "frame 7",
        ),
    ] {
        let (bad, message) = f.tool("set_color_effect", args.clone()).await;
        assert!(bad, "{args}");
        assert!(message.to_string().contains(says), "{args}: {message}");
    }
    assert_eq!(f.revision().await, rev, "a refusal changes nothing");
    let (bad, message) = f.tool("get_color_effect", json!({ "at": 7 })).await;
    assert!(bad && message.to_string().contains("instance"), "{message}");
}

#[tokio::test]
async fn a_read_only_server_refuses_to_set_an_effect() {
    let f = fixture(false, false).await;
    let (bad, message) = f
        .tool("set_color_effect", json!({ "at": 0, "style": "none" }))
        .await;
    assert!(
        bad && message.to_string().contains("read-only"),
        "{message}"
    );
}
