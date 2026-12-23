//! Reading a movie's sound against stand-in programs, so the arguments, the bound and a movie
//! without sound are checked on a computer without ffmpeg.
#![allow(clippy::expect_used)]

use std::ffi::OsString;
use std::path::Path;

use super::{parse_channels, sound_args};
use crate::error::FfmpegError;

fn text(args: &[OsString]) -> Vec<String> {
    args.iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect()
}

#[test]
fn the_channels_ffprobe_prints() {
    assert_eq!(parse_channels("2\n"), Some(2));
    assert_eq!(parse_channels("6,\n"), Some(6));
    assert_eq!(parse_channels(""), None, "no sound stream");
    assert_eq!(parse_channels("0\n"), None);
}

#[test]
fn reads_the_first_sound_stream_as_flac_for_as_long_as_the_pictures() {
    let args = text(&sound_args(Path::new("walk.mp4"), 2.5, 2).expect("args"));
    let at = |flag: &str| args.iter().position(|a| a == flag).expect(flag);
    assert_eq!(args[at("-map") + 1], "0:a:0");
    assert_eq!(args[at("-t") + 1], "2.500");
    assert_eq!(args[at("-c:a") + 1], "flac");
    assert_eq!(args.last().map(String::as_str), Some("pipe:1"));
    assert!(!args.contains(&"-ac".to_owned()), "stereo stays as it is");
    let surround = text(&sound_args(Path::new("walk.mp4"), 2.5, 6).expect("args"));
    let ac = surround
        .iter()
        .position(|a| a == "-ac")
        .expect("mixed down");
    assert_eq!(surround[ac + 1], "2");
}

#[test]
fn refuses_a_length_that_is_no_length() {
    for seconds in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(matches!(
            sound_args(Path::new("walk.mp4"), seconds, 2),
            Err(FfmpegError::Refused(_))
        ));
    }
}

#[cfg(unix)]
mod programs {
    use std::path::{Path, PathBuf};

    use super::super::read_sound_with;
    use crate::error::FfmpegError;
    use crate::tool::Tools;

    fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join(name);
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).expect("write script");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        path
    }

    /// ffprobe saying the movie's sound has `channels` (none when empty), and an ffmpeg writing
    /// `bytes` bytes of sound.
    fn tools(dir: &Path, channels: &str, bytes: usize) -> Tools {
        Tools {
            ffprobe: script(dir, "ffprobe", &format!("echo '{channels}'")),
            ffmpeg: script(dir, "ffmpeg", &format!("head -c {bytes} /dev/zero")),
        }
    }

    /// Runs `call` again while the script it runs is busy (`ETXTBSY`): a child forked by another
    /// test in this binary can hold a script written a moment ago open until its exec. The
    /// script is only busy for that moment, so a short wait and another try is the answer.
    fn busy_retry<T>(
        mut call: impl FnMut() -> Result<T, FfmpegError>,
    ) -> Result<T, FfmpegError> {
        for _ in 0..200 {
            match call() {
                Err(FfmpegError::Io(error)) if error.raw_os_error() == Some(26) => {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                other => return other,
            }
        }
        call()
    }

    #[test]
    fn a_movie_with_sound_without_it_and_with_too_much() {
        let dir = tempfile::tempdir().expect("dir");
        let movie = dir.path().join("walk.mp4");
        std::fs::write(&movie, b"movie").expect("movie");
        let with = tools(dir.path(), "2", 300);
        let read = busy_retry(|| read_sound_with(&with, &movie, 1.0, 1024)).expect("read");
        assert_eq!(read.map(|b| b.len()), Some(300));
        let silent = tools(dir.path(), "", 300);
        assert!(
            busy_retry(|| read_sound_with(&silent, &movie, 1.0, 1024))
                .expect("read")
                .is_none()
        );
        // Too much: ffmpeg is stopped part way, so it may say so either way, but never hand
        // back a cut sound.
        let long = tools(dir.path(), "2", 5000);
        assert!(matches!(
            busy_retry(|| read_sound_with(&long, &movie, 1.0, 1024)),
            Err(FfmpegError::Refused(_) | FfmpegError::Failed { .. })
        ));
    }
}
