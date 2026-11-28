//! Bringing a video in through the MCP server, with stand-in programs in the place of ffprobe
//! and ffmpeg (shell scripts that answer as they do), so the tools are checked on a computer
//! without ffmpeg.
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

/// A 64x36 movie at 30 frames a second, 2 seconds long; ffmpeg writes 24 such pictures and
/// leaves a note that it ran. The movie itself is an empty file in the export directory.
fn tools(dir: &Path) -> flare_ffmpeg::Tools {
    let exports = dir.join("exports");
    std::fs::create_dir_all(&exports).expect("exports");
    std::fs::write(exports.join("walk.mp4"), b"").expect("movie");
    flare_ffmpeg::Tools {
        ffprobe: script(
            dir,
            "ffprobe",
            r#"case "$*" in
  *format=duration*) echo "2.0" ;;
  *stream_side_data*) ;;
  *) echo "64,36,30/1,30/1" ;;
esac"#,
        ),
        ffmpeg: script(
            dir,
            "ffmpeg",
            &format!(
                "touch '{}'\nhead -c {} /dev/urandom",
                dir.join("ran").display(),
                24 * 64 * 36 * 4
            ),
        ),
    }
}

#[tokio::test]
async fn a_plan_reads_nothing_and_an_import_makes_a_layer_of_one_picture_a_frame() {
    let f = fixture_with_video_tools(tools).await;
    let plan = f
        .ok(
            "plan_video_import",
            json!({ "source": "walk.mp4", "fps": 12 }),
        )
        .await;
    assert_eq!(plan["frames"], 24);
    assert_eq!(
        plan["animation_seconds"], 1.0,
        "24 frames at the document's 24"
    );
    assert_eq!(plan["speed"], 2.0);
    assert!(!f.dir.path().join("ran").exists(), "nothing was read");

    let done = f
        .ok(
            "import_video",
            json!({ "source": "walk.mp4", "fps": 12, "frame": 5, "opacity": 25 }),
        )
        .await;
    assert_eq!(
        (done["frames"].as_u64(), done["frame"].as_u64()),
        (Some(24), Some(5))
    );
    assert_eq!(done["distinct_pictures"], 24);
    // Twelve pictures a second shown at 24 would play the sound out of step with them.
    assert_eq!(done["sound"]["kept"], false);
    let why = done["sound"]["why"].as_str().expect("why");
    assert!(why.contains("speed"), "{why}");
    let info = f.ok("get_info", json!({})).await;
    let text = info.to_string();
    assert!(
        text.contains("walk"),
        "the layer is named for the file: {text}"
    );
}

#[tokio::test]
async fn a_movie_outside_the_export_directory_a_missing_one_and_a_bad_length_are_refused() {
    let f = fixture_with_video_tools(tools).await;
    let (is_error, message) = f
        .tool("import_video", json!({ "source": "../p.flare" }))
        .await;
    assert!(is_error, "{message}");
    let (is_error, message) = f
        .tool("import_video", json!({ "source": "missing.mp4" }))
        .await;
    assert!(
        is_error && message.to_string().contains("not a file"),
        "{message}"
    );
    // Refused by the plan, before anything is read.
    let (is_error, message) = f
        .tool(
            "import_video",
            json!({ "source": "walk.mp4", "fps": 240, "max_minutes": 0 }),
        )
        .await;
    assert!(
        is_error && message.to_string().contains("60 minutes"),
        "{message}"
    );
    assert!(!f.dir.path().join("ran").exists(), "nothing was read");
}

#[tokio::test]
async fn video_pictures_are_photos_unless_asked_to_stay_lossless() {
    let f = fixture_with_video_tools(tools).await;
    let plan = |args| f.ok("plan_video_import", args);
    assert_eq!(
        plan(json!({ "source": "walk.mp4" })).await["photo_quality"],
        92
    );
    assert_eq!(
        plan(json!({ "source": "walk.mp4", "quality": 55 })).await["photo_quality"],
        55
    );
    assert!(
        plan(json!({ "source": "walk.mp4", "lossless": true })).await["photo_quality"].is_null()
    );
    let done = f
        .ok(
            "import_video",
            json!({ "source": "walk.mp4", "fps": 12, "quality": 70 }),
        )
        .await;
    assert_eq!(done["plan"]["photo_quality"], 70);
    let info = f.ok("get_info", json!({})).await;
    assert_eq!(
        info["bitmaps"]["photos"], info["bitmaps"]["count"],
        "every picture a photo"
    );
    let (is_error, _) = f
        .tool(
            "plan_video_import",
            json!({ "source": "walk.mp4", "quality": 0 }),
        )
        .await;
    assert!(is_error, "a quality of 0 is refused");
}

/// Half a second of a quiet tone at 8 kHz, as a mono WAV.
fn wav() -> Vec<u8> {
    let samples: Vec<i16> = (0..4000).map(|i| ((i % 40) as i16 - 20) * 300).collect();
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::new();
    for part in [
        &b"RIFF"[..],
        &(36 + data_len).to_le_bytes(),
        b"WAVEfmt ",
        &16_u32.to_le_bytes(),
        &1_u16.to_le_bytes(),
        &1_u16.to_le_bytes(),
        &8000_u32.to_le_bytes(),
        &16_000_u32.to_le_bytes(),
        &2_u16.to_le_bytes(),
        &16_u16.to_le_bytes(),
        b"data",
        &data_len.to_le_bytes(),
    ] {
        out.extend_from_slice(part);
    }
    for sample in samples {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}

/// The movie of [`tools`] at the document's 24 frames a second, with a sound.
fn tools_with_sound(dir: &Path) -> flare_ffmpeg::Tools {
    let exports = dir.join("exports");
    std::fs::create_dir_all(&exports).expect("exports");
    std::fs::write(exports.join("talk.mp4"), b"").expect("movie");
    let sound = dir.join("sound.wav");
    std::fs::write(&sound, wav()).expect("wav");
    flare_ffmpeg::Tools {
        ffprobe: script(
            dir,
            "ffprobe",
            r#"case "$*" in
  *stream=channels*) echo "1" ;;
  *format=duration*) echo "1.0" ;;
  *stream_side_data*) ;;
  *) echo "64,36,24/1,24/1" ;;
esac"#,
        ),
        ffmpeg: script(
            dir,
            "ffmpeg",
            &format!(
                r#"case "$*" in
  *0:a:0*) cat '{}' ;;
  *) head -c {} /dev/zero ;;
esac"#,
                sound.display(),
                24 * 64 * 36 * 4
            ),
        ),
    }
}

#[tokio::test]
async fn a_video_brings_its_sound_and_the_library_lists_it() {
    let f = fixture_with_video_tools(tools_with_sound).await;
    let done = f.ok("import_media", json!({ "source": "talk.mp4" })).await;
    assert_eq!(done["sound"]["kept"], true, "{done}");
    assert_eq!(done["imported"]["sound_seconds"], 0.5);
    let listed = f.ok("list_media", json!({})).await;
    assert_eq!(listed["media"][0]["sound_seconds"], 0.5);
}
