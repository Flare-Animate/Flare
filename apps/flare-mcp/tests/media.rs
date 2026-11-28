//! The Library's pictures and videos through the MCP server: import, list, place as clips, trim
//! and remove. A video is read with stand-in programs in the place of ffprobe and ffmpeg.
#![cfg(unix)]
#![allow(clippy::expect_used)]

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use common::fixture_with_video_tools;
use serde_json::json;

fn script(dir: &Path, name: &str, body: &str) -> std::path::PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).expect("write");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    path
}

fn write_png(path: &Path, width: u32, height: u32) {
    let file = std::io::BufWriter::new(std::fs::File::create(path).expect("create"));
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    let mut writer = encoder.write_header().expect("header");
    writer
        .write_image_data(&vec![150; (width * height * 4) as usize])
        .expect("data");
}

/// A one-second 64x36 movie at 24 frames a second and a 32x32 picture in the export directory.
fn tools(dir: &Path) -> flare_ffmpeg::Tools {
    let exports = dir.join("exports");
    std::fs::create_dir_all(&exports).expect("exports");
    std::fs::write(exports.join("walk.mp4"), b"").expect("movie");
    write_png(&exports.join("sky.png"), 32, 32);
    std::fs::write(exports.join("notes.txt"), b"hi").expect("notes");
    flare_ffmpeg::Tools {
        ffprobe: script(
            dir,
            "ffprobe",
            r#"case "$*" in
  *format=duration*) echo "1.0" ;;
  *stream_side_data*) ;;
  *) echo "64,36,24/1,24/1" ;;
esac"#,
        ),
        ffmpeg: script(
            dir,
            "ffmpeg",
            &format!("head -c {} /dev/urandom", 24 * 64 * 36 * 4),
        ),
    }
}

#[tokio::test]
async fn pictures_and_videos_go_into_the_library_and_onto_the_timeline_as_clips() {
    let f = fixture_with_video_tools(tools).await;
    let video = f.ok("import_media", json!({ "source": "walk.mp4" })).await;
    assert_eq!(video["imported"]["kind"], "video");
    assert_eq!(video["imported"]["frames"], 24);
    let picture = f
        .ok(
            "import_media",
            json!({ "source": "sky.png", "name": "sky" }),
        )
        .await;
    assert_eq!(picture["imported"]["kind"], "image");
    let again = f.ok("import_media", json!({ "source": "sky.png" })).await;
    assert_eq!(
        again["already_there"], true,
        "the same picture is kept once"
    );
    let listed = f.ok("list_media", json!({})).await;
    assert_eq!(listed["media"].as_array().map(Vec::len), Some(2));

    let placed = f
        .ok("place_media", json!({ "asset": "walk", "frame": 4 }))
        .await;
    assert_eq!(
        (placed["start"].as_u64(), placed["frames"].as_u64()),
        (Some(4), Some(24))
    );
    let layer = placed["layer"].as_str().expect("layer").to_owned();
    let trimmed = f
        .ok(
            "trim_clip",
            json!({ "layer": layer, "start": 4, "to": 6, "end": 20 }),
        )
        .await;
    assert_eq!(trimmed["start"], 6);

    let (is_error, message) = f.tool("remove_media", json!({ "asset": "walk" })).await;
    assert!(
        is_error && message.to_string().contains("still on the timeline"),
        "{message}"
    );
    let removed = f.ok("remove_media", json!({ "asset": "sky" })).await;
    assert_eq!(removed["removed"]["name"], "sky");
}

#[tokio::test]
async fn a_video_kept_in_the_library_makes_no_layer_and_bad_requests_are_refused() {
    let f = fixture_with_video_tools(tools).await;
    let done = f
        .ok(
            "import_video",
            json!({ "source": "walk.mp4", "to_library": true }),
        )
        .await;
    assert!(done["layer"].is_null() && done["frame"].is_null());
    let (is_error, message) = f
        .tool("import_media", json!({ "source": "notes.txt" }))
        .await;
    assert!(
        is_error && message.to_string().contains("not a picture or a video"),
        "{message}"
    );
    let (is_error, message) = f.tool("place_media", json!({ "asset": "nothing" })).await;
    assert!(
        is_error && message.to_string().contains("no picture or video"),
        "{message}"
    );
    let placed = f.ok("place_media", json!({ "asset": "walk" })).await;
    let layer = placed["layer"].as_str().expect("layer").to_owned();
    let (is_error, message) = f
        .tool("trim_clip", json!({ "layer": layer, "start": 0 }))
        .await;
    assert!(is_error && message.to_string().contains("to"), "{message}");
}
