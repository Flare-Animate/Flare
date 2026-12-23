//! Text objects through the MCP server.
#![allow(clippy::expect_used)]

mod common;

use common::{Fixture, fixture_with_fonts};
use serde_json::json;

async fn with_hack(write: bool) -> Fixture {
    fixture_with_fonts(
        write,
        true,
        vec![epaint_default_fonts::HACK_REGULAR.to_vec()],
    )
    .await
}

/// How many pixels are mostly `wanted`'s color: letters are anti-aliased, so few are exact.
fn colored(path: &str, wanted: [u8; 4]) -> usize {
    let file = std::io::BufReader::new(std::fs::File::open(path).expect("open"));
    let mut reader = png::Decoder::new(file).read_info().expect("info");
    let mut buf = vec![0; reader.output_buffer_size().expect("size")];
    let info = reader.next_frame(&mut buf).expect("frame");
    buf[..info.buffer_size()]
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|px| {
            (0..3).all(|c| {
                if wanted[c] == 255 {
                    px[c] > 200
                } else {
                    px[c] < 100
                }
            })
        })
        .count()
}

#[tokio::test]
async fn text_is_added_drawn_changed_and_taken_apart() {
    let f = with_hack(true).await;
    let added = f
        .ok(
            "add_text",
            json!({ "text": "Hi", "x": 2, "y": 1, "family": "Hack", "size": 14, "color": "FF0000" }),
        )
        .await;
    let shape = added["shape"].as_str().expect("id").to_owned();
    let png = f.ok("export_png", json!({ "frame": 0, "name": "a" })).await;
    let reds = colored(png["path"].as_str().expect("path"), [255, 0, 0, 255]);
    assert!(reds > 10, "the letters are drawn: {reds}");

    let before = f.revision().await;
    f.ok(
        "set_text",
        json!({ "shape": shape, "text": "Ho", "size": 12, "color": "0000FF" }),
    )
    .await;
    assert!(f.revision().await > before);
    let png = f.ok("export_png", json!({ "frame": 0, "name": "b" })).await;
    let path = png["path"].as_str().expect("path");
    assert_eq!(colored(path, [255, 0, 0, 255]), 0, "no longer red");
    assert!(colored(path, [0, 0, 255, 255]) > 10, "now blue");

    f.ok("break_text", json!({ "shape": shape })).await;
    let (is_error, message) = f
        .tool("set_text", json!({ "shape": shape, "size": 9 }))
        .await;
    assert!(is_error && message.as_str().expect("m").contains("not text"));

    // The undo steps are whole: taking apart, then changing, then adding.
    f.ok("undo", json!({})).await;
    f.ok("set_text", json!({ "shape": shape, "size": 9 })).await;
}

#[tokio::test]
async fn text_that_cannot_be_set_is_refused_and_a_read_only_server_does_not_change_it() {
    let f = with_hack(true).await;
    let before = f.revision().await;
    for args in [
        json!({ "text": "  ", "x": 0, "y": 0 }),
        json!({ "text": "x", "x": 0, "y": 0, "size": 0 }),
        json!({ "text": "x", "x": 0, "y": 0, "size": 100000 }),
        json!({ "text": "x", "x": 0, "y": 0, "color": "nope" }),
    ] {
        let (is_error, _) = f.tool("add_text", args.clone()).await;
        assert!(is_error, "{args}");
    }
    let (is_error, _) = f
        .tool(
            "set_text",
            json!({ "shape": "00000000-0000-0000-0000-000000000000", "size": 9 }),
        )
        .await;
    assert!(is_error);
    assert_eq!(f.revision().await, before, "nothing changed");

    let read_only = with_hack(false).await;
    let (is_error, message) = read_only
        .tool("add_text", json!({ "text": "x", "x": 0, "y": 0 }))
        .await;
    assert!(is_error && message.as_str().expect("m").contains("read-only"));
    let listed = read_only.ok("list_fonts", json!({})).await;
    assert!(
        listed["families"]
            .as_array()
            .expect("list")
            .iter()
            .any(|f| f == "Hack"),
        "{listed}"
    );
}

/// A server whose Google Fonts come from a cache holding Squada One (a small OFL font, licence
/// text beside it) and never from the network.
async fn with_google_cache() -> Fixture {
    let base = with_hack(true).await;
    let (dir, path) = (base.dir, base.path);
    let fonts = dir.path().join("fonts");
    let family = flare_text::google::family_named("Squada One").expect("in the catalog");
    let file = fonts.join(&family.cache_names()[0]);
    std::fs::create_dir_all(file.parent().expect("parent")).expect("dirs");
    std::fs::write(
        &file,
        include_bytes!("../../../crates/foundation/flare-text/data/test/SquadaOne-Regular.ttf"),
    )
    .expect("write font");
    let offline = |url: &str| {
        Err(flare_webfonts::FetchError::Download {
            url: url.into(),
            reason: "offline".into(),
        })
    };
    let downloader = flare_webfonts::Downloader::new(Some(flare_webfonts::Cache::new(fonts)))
        .with_transport(offline);
    common::serve_with(dir, path, true, true, |server| {
        server.with_google_fonts(Some(downloader))
    })
    .await
}

#[tokio::test]
async fn text_in_a_google_font_is_downloaded_first_and_one_that_cannot_be_is_an_error() {
    let f = with_google_cache().await;
    let listed = f.ok("list_fonts", json!({})).await;
    assert!(
        listed["google"]
            .as_array()
            .expect("list")
            .iter()
            .any(|f| f == "Roboto"),
        "{listed}"
    );
    let added = f
        .ok(
            "add_text",
            json!({ "text": "Flare", "x": 0, "y": 0, "family": "Squada One", "size": 14 }),
        )
        .await;
    let shape = added["shape"].as_str().expect("id").to_owned();
    let listed = f.ok("list_fonts", json!({})).await;
    assert!(
        listed["families"]
            .as_array()
            .expect("list")
            .iter()
            .any(|f| f == "Squada One"),
        "the downloaded family is not listed: {listed}"
    );
    let before = f.revision().await;
    let (is_error, message) = f
        .tool("set_text", json!({ "shape": shape, "family": "Abel" }))
        .await;
    assert!(is_error, "{message}");
    let message = message.as_str().expect("message");
    assert!(
        message.contains("Abel") && message.contains("offline"),
        "{message}"
    );
    assert_eq!(f.revision().await, before, "nothing changed");
}

#[tokio::test]
async fn text_joins_a_keyframe_that_holds_a_drawing_and_stays_editable_there() {
    let f = with_hack(true).await;
    f.ok(
        "draw_rect",
        json!({ "x": 30, "y": 0, "width": 10, "height": 10, "start": 0, "duration": 1 }),
    )
    .await;
    // The layer's keyframe at frame 0 takes the text as one more element; a second keyframe
    // there used to overlap the first and be refused.
    let added = f
        .ok(
            "add_text",
            json!({ "text": "Hi", "x": 2, "y": 1, "family": "Hack", "size": 14, "color": "FF0000" }),
        )
        .await;
    assert_eq!(added["element"], 1, "above the rectangle");
    let layer = &f.ok("get_info", json!({})).await["scenes"][0]["layers"][0];
    assert_eq!(
        (layer["spans"].as_u64(), layer["elements"].as_u64()),
        (Some(1), Some(2))
    );

    // Found as the second element, it can still be changed and taken apart.
    let shape = added["shape"].as_str().expect("id").to_owned();
    f.ok("set_text", json!({ "shape": shape, "text": "Ho" }))
        .await;
    f.ok("break_text", json!({ "shape": shape })).await;
    let layer = &f.ok("get_info", json!({})).await["scenes"][0]["layers"][0];
    assert_eq!(layer["elements"], 2);
}

#[tokio::test]
async fn text_on_a_locked_layer_is_refused_and_changes_nothing() {
    let f = with_hack(true).await;
    f.ok("layer_operation", json!({ "operation": "lock" }))
        .await;
    let before = f.revision().await;
    let (is_error, message) = f
        .tool(
            "add_text",
            json!({ "text": "Hi", "x": 0, "y": 0, "family": "Hack" }),
        )
        .await;
    assert!(
        is_error && message.as_str().expect("m").contains("locked"),
        "{message}"
    );
    assert_eq!(f.revision().await, before);
}
