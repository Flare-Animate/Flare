//! Find and Replace through the MCP server.
#![allow(clippy::expect_used)]

mod common;

use common::{Fixture, fixture_with_fonts};
use serde_json::json;

async fn with_hack(write: bool) -> Fixture {
    fixture_with_fonts(
        write,
        false,
        vec![epaint_default_fonts::HACK_REGULAR.to_vec()],
    )
    .await
}

#[tokio::test]
async fn text_layer_names_and_fonts_are_searched_and_replaced() {
    let f = with_hack(true).await;
    f.ok(
        "add_text",
        json!({ "text": "Hello World", "x": 0, "y": 0, "family": "Hack", "size": 20 }),
    )
    .await;

    let found = f
        .ok("find_search", json!({ "kind": "text", "query": "hello" }))
        .await;
    assert_eq!(found["count"], 1);
    assert_eq!(found["truncated"], false);
    assert_eq!(found["hits"][0]["field"], "text");
    assert_eq!(found["hits"][0]["found"], "Hello");
    assert_eq!(found["hits"][0]["context"], "Hello World");
    assert_eq!(found["hits"][0]["layer_name"], "Layer 1");
    assert_eq!(found["hits"][0]["at"]["kind"], "scene");
    assert_eq!(found["hits"][0]["at"]["index"], 0);

    assert_eq!(
        f.ok(
            "find_search",
            json!({ "kind": "text", "query": "hello", "match_case": true })
        )
        .await["count"],
        0
    );
    assert_eq!(
        f.ok(
            "find_search",
            json!({ "kind": "text", "query": "Hell", "whole_word": true })
        )
        .await["count"],
        0
    );
    let regex = f
        .ok(
            "find_search",
            json!({ "kind": "text", "query": "H(el+)o", "regex": true }),
        )
        .await;
    assert_eq!(regex["hits"][0]["found"], "Hello");

    let before = f.revision().await;
    let replaced = f
        .ok(
            "find_replace",
            json!({ "kind": "text", "query": "World", "replacement": "There" }),
        )
        .await;
    assert_eq!(replaced["changed"], true);
    assert_eq!(replaced["replaced"], 1);
    assert_eq!(replaced["skipped"], 0);
    assert!(f.revision().await > before);
    assert_eq!(
        f.ok("find_search", json!({ "query": "There" })).await["count"],
        1
    );
    assert_eq!(
        f.ok("find_search", json!({ "query": "world" })).await["count"],
        0
    );

    // One undo step puts the old words back.
    f.ok("undo", json!({})).await;
    assert_eq!(
        f.ok("find_search", json!({ "query": "World" })).await["count"],
        1
    );
    f.ok("redo", json!({})).await;

    let renamed = f
        .ok(
            "find_replace",
            json!({ "kind": "text", "query": "Layer", "replacement": "Row" }),
        )
        .await;
    assert_eq!(renamed["replaced"], 1);
    let info = f.ok("get_info", json!({})).await;
    assert_eq!(info["scenes"][0]["layers"][0]["name"], "Row 1");

    let fonts = f
        .ok("find_search", json!({ "kind": "font", "query": "hack" }))
        .await;
    assert_eq!(fonts["count"], 1);
    assert_eq!(fonts["hits"][0]["field"], "font");
    assert_eq!(fonts["hits"][0]["found"], "Hack");
    let font_replaced = f
        .ok(
            "find_replace",
            json!({ "kind": "font", "query": "Hack", "replacement": "Hack" }),
        )
        .await;
    assert_eq!(font_replaced["replaced"], 1);
}

#[tokio::test]
async fn colors_and_symbols_are_searched_and_replaced() {
    let f = with_hack(true).await;
    f.ok(
        "draw_rect",
        json!({
            "x": 0, "y": 0, "width": 20, "height": 20,
            "color": "FF0000", "stroke": "00FF00"
        }),
    )
    .await;
    let red = f
        .ok(
            "find_search",
            json!({ "kind": "color", "query": "#ff0000ff" }),
        )
        .await;
    assert_eq!(red["count"], 1);
    assert_eq!(red["hits"][0]["field"], "fill");
    assert_eq!(red["hits"][0]["found"], "#ff0000");
    let green = f
        .ok("find_search", json!({ "kind": "color", "query": "00ff00" }))
        .await;
    assert_eq!(green["count"], 1);
    assert_eq!(green["hits"][0]["field"], "stroke");
    let recoloured = f
        .ok(
            "find_replace",
            json!({
                "kind": "color", "query": "ff0000", "replacement": "0000ff",
                "scope": "document"
            }),
        )
        .await;
    assert_eq!(recoloured["replaced"], 1);
    assert_eq!(
        f.ok("find_search", json!({ "kind": "color", "query": "ff0000" }))
            .await["count"],
        0
    );
    assert_eq!(
        f.ok("find_search", json!({ "kind": "color", "query": "0000ff" }))
            .await["count"],
        1
    );

    let first = f.ok("add_symbol", json!({ "name": "First" })).await["symbol"]
        .as_str()
        .expect("id")
        .to_owned();
    let second = f.ok("add_symbol", json!({ "name": "Second" })).await["symbol"]
        .as_str()
        .expect("id")
        .to_owned();
    f.ok(
        "place_instance",
        json!({ "symbol": first, "start": 3, "duration": 1 }),
    )
    .await;
    let found = f
        .ok("find_search", json!({ "kind": "symbol", "query": "First" }))
        .await;
    assert_eq!(found["count"], 1);
    assert_eq!(found["hits"][0]["field"], "instance");
    assert_eq!(found["hits"][0]["found"], "First");
    let hit = found["hits"][0].clone();
    let swapped = f
        .ok(
            "find_replace",
            json!({
                "kind": "symbol", "query": first, "replacement": second,
                "only": 0
            }),
        )
        .await;
    assert_eq!(swapped["replaced"], 1);
    assert_eq!(
        f.ok("find_search", json!({ "kind": "symbol", "query": first }))
            .await["count"],
        0
    );
    let now = f
        .ok(
            "find_search",
            json!({ "kind": "symbol", "query": "Second" }),
        )
        .await;
    assert_eq!(now["count"], 1);
    assert_eq!(now["hits"][0]["found"], "Second");
    assert_eq!(now["hits"][0]["element"], hit["element"]);
}

#[tokio::test]
async fn bad_queries_and_read_only_servers_do_not_change_the_project() {
    let f = with_hack(true).await;
    let before = f.revision().await;
    let (is_error, message) = f
        .tool(
            "find_search",
            json!({ "kind": "text", "query": "(", "regex": true }),
        )
        .await;
    assert!(is_error && message.as_str().expect("text").contains("pattern"));
    let (is_error, message) = f
        .tool(
            "find_search",
            json!({ "kind": "symbol", "query": "missing" }),
        )
        .await;
    assert!(is_error && message.as_str().expect("text").contains("symbol"));
    let (is_error, message) = f
        .tool(
            "find_replace",
            json!({ "kind": "text", "query": "zzz", "replacement": "x" }),
        )
        .await;
    assert!(
        is_error && message.as_str().expect("text").contains("nothing matches"),
        "{message}"
    );
    let (is_error, message) = f
        .tool(
            "find_replace",
            json!({ "kind": "text", "query": "x", "replacement": "y", "only": 5 }),
        )
        .await;
    assert!(is_error && message.as_str().expect("text").contains("hit"));
    assert_eq!(f.revision().await, before);

    let read_only = with_hack(false).await;
    let (is_error, message) = read_only
        .tool(
            "find_replace",
            json!({ "kind": "text", "query": "x", "replacement": "y" }),
        )
        .await;
    assert!(is_error && message.as_str().expect("text").contains("read-only"));
}
