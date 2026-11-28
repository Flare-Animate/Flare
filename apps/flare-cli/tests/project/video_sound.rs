//! `flare video-import` keeps the video's sound, with stand-ins for ffprobe and ffmpeg: an
//! ffprobe that says the movie has a mono sound and an ffmpeg that hands over a WAV as its sound
//! and blank pictures otherwise.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;

use super::*;

fn script(dir: &Path, name: &str, body: &str) {
    let path = dir.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).expect("write");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
}

/// Half a second of a quiet tone at 8 kHz, as a mono WAV.
fn wav() -> Vec<u8> {
    let samples: Vec<i16> = (0..4000).map(|i| ((i % 40) as i16 - 20) * 300).collect();
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&8000_u32.to_le_bytes());
    out.extend_from_slice(&16_000_u32.to_le_bytes());
    out.extend_from_slice(&2_u16.to_le_bytes());
    out.extend_from_slice(&16_u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for sample in samples {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}

/// A 320x180 movie at 24 frames a second, one second long, with a sound.
fn stand_ins(dir: &Path) -> std::path::PathBuf {
    let bin = dir.join("bin");
    std::fs::create_dir(&bin).expect("bin");
    let sound = dir.join("sound.wav");
    std::fs::write(&sound, wav()).expect("wav");
    script(
        &bin,
        "ffprobe",
        r#"case "$*" in
  *stream=channels*) echo "1" ;;
  *format=duration*) echo "1" ;;
  *stream_side_data*) ;;
  *) echo "320,180,24/1,24/1" ;;
esac"#,
    );
    script(
        &bin,
        "ffmpeg",
        &format!(
            r#"case "$*" in
  *0:a:0*) cat '{}' ;;
  *) head -c {} /dev/zero ;;
esac"#,
            sound.display(),
            24 * 160 * 90 * 4
        ),
    );
    bin
}

fn json_with(bin: &Path, args: &[&str]) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_flare"))
        .args(args)
        .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
        .output()
        .expect("run cli");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("json")
}

#[test]
fn the_videos_sound_comes_with_it_and_is_listed_with_it() {
    let dir = tempfile::tempdir().expect("dir");
    let bin = stand_ins(dir.path());
    let file = path(dir.path());
    json(&["new", &file]);
    let movie = dir.path().join("walk.mp4").to_string_lossy().into_owned();
    let done = json_with(&bin, &["video-import", &file, &movie, "--max-side", "160"]);
    assert_eq!(done["sound"]["kept"], true, "{done}");
    assert_eq!(done["sound"]["seconds"], 0.5);
    // Saved with the project: listing it again reads the sound back.
    let listed = json(&["media", "list", &file]);
    assert_eq!(listed["media"][0]["sound_seconds"], 0.5);
}

#[test]
fn pictures_taken_at_another_rate_leave_the_sound_out_and_say_why() {
    let dir = tempfile::tempdir().expect("dir");
    let bin = stand_ins(dir.path());
    let file = path(dir.path());
    json(&["new", &file]);
    let movie = dir.path().join("walk.mp4").to_string_lossy().into_owned();
    let done = json_with(
        &bin,
        &[
            "video-import",
            &file,
            &movie,
            "--max-side",
            "160",
            "--fps",
            "12",
            "--library",
        ],
    );
    assert_eq!(done["sound"]["kept"], false);
    let why = done["sound"]["why"].as_str().expect("why");
    assert!(why.contains("speed"), "{why}");
    let listed = json(&["media", "list", &file]);
    assert!(listed["media"][0]["sound_seconds"].is_null());
}
