//! The tours through the MCP server.
#![allow(clippy::expect_used)]

mod common;

use common::fixture;
use serde_json::json;

#[tokio::test]
async fn the_tours_are_listed_in_a_language_and_a_bad_ask_is_refused() {
    let f = fixture(false, false).await;
    let all = f.ok("list_tours", json!({})).await;
    assert_eq!(all[0]["id"], "welcome");
    let one = f
        .ok("list_tours", json!({ "id": "rig", "language": "fr" }))
        .await;
    assert_eq!(one[0]["steps"][0]["target"], "menu.window");
    assert_eq!(one[0]["steps"][0]["done"], "panel.rigs");
    for bad in [json!({ "id": "nonsense" }), json!({ "language": "xx" })] {
        let (is_error, _) = f.tool("list_tours", bad.clone()).await;
        assert!(is_error, "{bad} must be refused");
    }
}
