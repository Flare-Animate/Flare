//! `frame_operation` `copy_drawing` through the MCP server: what one frame shows, copied onto a
//! run of frames in the same place. Where the copies land is tested in `flare_tools`; here the
//! wiring and the refusals.
#![allow(clippy::expect_used)]

mod common;

use common::fixture;
use serde_json::json;

#[tokio::test]
async fn what_one_frame_shows_goes_onto_a_run_of_frames_and_bad_requests_change_nothing() {
    let f = fixture(true, false).await;
    f.ok(
        "draw_rect",
        json!({ "x": 30, "y": 40, "width": 10, "height": 10, "duration": 8 }),
    )
    .await;
    let done = f
        .ok(
            "frame_operation",
            json!({ "operation": "copy_drawing", "at": 0, "dest": 3, "to": 4 }),
        )
        .await;
    assert_eq!(done["copies"], 1, "one keyframe from frame 3");
    let spans = f.ok("get_info", json!({})).await["scenes"][0]["layers"][0]["spans"].as_u64();
    assert_eq!(
        spans,
        Some(2),
        "split before 3 only: the frames after 4 are not made a keyframe"
    );

    let before = f.revision().await;
    for refused in [
        json!({ "operation": "copy_drawing", "at": 0 }),
        json!({ "operation": "copy_drawing", "at": 40, "dest": 1 }),
        json!({ "operation": "copy_drawing", "at": 0, "dest": 5, "to": 2 }),
    ] {
        let (bad, message) = f.tool("frame_operation", refused).await;
        assert!(bad, "{message}");
    }
    assert_eq!(f.revision().await, before, "nothing changed");
}
