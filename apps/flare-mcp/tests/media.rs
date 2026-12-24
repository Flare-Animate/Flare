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
        is_error
            && message
                .to_string()
                .contains("not a picture, a video or a sound"),
        "{message}"
    );
    let (is_error, message) = f.tool("place_media", json!({ "asset": "nothing" })).await;
    assert!(
        is_error && message.to_string().contains("no picture, video or sound"),
        "{message}"
    );
    let placed = f.ok("place_media", json!({ "asset": "walk" })).await;
    let layer = placed["layer"].as_str().expect("layer").to_owned();
    let (is_error, message) = f
        .tool("trim_clip", json!({ "layer": layer, "start": 0 }))
        .await;
    assert!(is_error && message.to_string().contains("to"), "{message}");
}

#[tokio::test]
async fn a_sound_comes_into_the_library_and_moves_freely_on_the_timeline() {
    let f = fixture_with_video_tools(tools).await;
    let samples = vec![0_i16; 8000];
    let wav = flare_audio::wav_pcm16(&samples, 8000, 1).expect("wav");
    std::fs::write(f.dir.path().join("exports").join("beat.wav"), wav).expect("wav");
    let sound = f.ok("import_media", json!({ "source": "beat.wav" })).await;
    assert_eq!(sound["imported"]["kind"], "audio");
    assert_eq!(sound["imported"]["frames"], 24, "one second");
    let placed = f
        .ok("place_media", json!({ "asset": "beat", "frame": 3 }))
        .await;
    let layer = placed["layer"].as_str().expect("layer").to_owned();
    let along = f
        .ok("move_clip", json!({ "layer": layer, "start": 3, "to": 9 }))
        .await;
    assert_eq!(along["layer"].as_str(), Some(layer.as_str()));
    let below = f
        .ok(
            "move_clip",
            json!({ "layer": layer, "start": 9, "to": 2, "new_layer": true }),
        )
        .await;
    assert_ne!(below["layer"].as_str(), Some(layer.as_str()), "a new layer");
    let (is_error, message) = f.tool("remove_media", json!({ "asset": "beat" })).await;
    assert!(
        is_error && message.to_string().contains("still on the timeline"),
        "{message}"
    );
    let (is_error, message) = f
        .tool("move_clip", json!({ "layer": layer, "start": 9, "to": 1 }))
        .await;
    assert!(
        is_error && message.to_string().contains("cannot move"),
        "{message}"
    );
}

#[tokio::test]
async fn a_picture_imported_with_a_frame_goes_straight_onto_the_timeline_in_one_step() {
    let f = fixture_with_video_tools(tools).await;
    let done = f
        .ok("import_media", json!({ "source": "sky.png", "frame": 5 }))
        .await;
    assert_eq!(done["imported"]["kind"], "image");
    assert_eq!(done["start"], 5);
    assert!(done["layer"].is_string(), "{done}");
    f.ok("undo", json!({})).await;
    let listed = f.ok("list_media", json!({})).await;
    assert_eq!(
        listed["media"].as_array().map(Vec::len),
        Some(0),
        "one undo takes the picture out of the Library too"
    );
    let (is_error, message) = f
        .tool(
            "import_media",
            json!({ "source": "sky.png", "layer": "00000000-0000-0000-0000-000000000000" }),
        )
        .await;
    assert!(
        is_error && message.to_string().contains("frame"),
        "{message}"
    );
    let listed = f.ok("list_media", json!({})).await;
    assert_eq!(
        listed["media"].as_array().map(Vec::len),
        Some(0),
        "nothing in"
    );
}

#[tokio::test]
async fn replacing_a_picture_rejects_non_image_sources() {
    let f = fixture_with_video_tools(tools).await;
    f.ok("import_media", json!({"source":"sky.png"})).await;
    f.ok("import_media", json!({"source":"walk.mp4"})).await;
    let (failed, err) = f
        .tool("replace_image", json!({"asset":"sky.png","source":"walk"}))
        .await;
    assert!(failed && err.to_string().contains("still images"), "{err}");
}
