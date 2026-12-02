//! A movie's sound, read out as FLAC for the editor to keep with the movie's pictures: lossless,
//! about half the room of plain samples, an encoder every ffmpeg has, and a format Flare's own
//! decoder reads. Only the first sound stream is read, from the movie's start, for as long as
//! the pictures were read, mixed down to two channels when it has more.

use std::ffi::OsString;
use std::path::Path;

use crate::encode::check_path;
use crate::error::FfmpegError;
use crate::run;
use crate::tool::Tools;

/// The most channels the sound is kept with; more are mixed down to stereo.
const MAX_CHANNELS: u32 = 2;

/// How many channels the movie's first sound stream has, or `None` when it has no sound.
pub fn sound_channels_with(tools: &Tools, path: &Path) -> Result<Option<u32>, FfmpegError> {
    check_path(path)?;
    let args: Vec<OsString> = [
        "-v",
        "error",
        "-select_streams",
        "a:0",
        "-show_entries",
        "stream=channels",
        "-of",
        "csv=p=0",
    ]
    .iter()
    .map(OsString::from)
    .chain(std::iter::once(path.as_os_str().to_owned()))
    .collect();
    let out = run::capture(&tools.ffprobe, &args, "read the movie's sound", 4096)?;
    Ok(parse_channels(&String::from_utf8_lossy(&out)))
}

/// The channel count ffprobe printed for a sound stream; nothing printed is no sound.
pub(crate) fn parse_channels(text: &str) -> Option<u32> {
    text.lines()
        .find_map(|line| line.trim().trim_end_matches(',').parse::<u32>().ok())
        .filter(|n| *n > 0)
}

/// The first `seconds` of the movie's sound, as a FLAC file of at most `max_bytes`; `None` when
/// the movie has no sound. A longer one is refused rather than cut, so the caller can say why
/// the sound was left out.
pub fn read_sound_with(
    tools: &Tools,
    path: &Path,
    seconds: f64,
    max_bytes: u64,
) -> Result<Option<Vec<u8>>, FfmpegError> {
    let Some(channels) = sound_channels_with(tools, path)? else {
        return Ok(None);
    };
    let args = sound_args(path, seconds, channels)?;
    let flac = run::capture(&tools.ffmpeg, &args, "read the movie's sound", max_bytes)?;
    if flac.is_empty() {
        return Ok(None);
    }
    Ok(Some(flac))
}

/// The arguments that read the first `seconds` of the first sound stream as FLAC.
pub(crate) fn sound_args(
    path: &Path,
    seconds: f64,
    channels: u32,
) -> Result<Vec<OsString>, FfmpegError> {
    check_path(path)?;
    if !(seconds.is_finite() && seconds > 0.0 && seconds <= 86_400.0) {
        return Err(FfmpegError::Refused(format!(
            "{seconds} seconds of sound cannot be read"
        )));
    }
    let mut args: Vec<OsString> = ["-hide_banner", "-loglevel", "error", "-i"]
        .iter()
        .map(OsString::from)
        .collect();
    args.push(path.as_os_str().to_owned());
    args.extend(
        ["-map", "0:a:0", "-vn", "-sn", "-dn", "-t"]
            .iter()
            .map(OsString::from),
    );
    args.push(format!("{seconds:.3}").into());
    if channels > MAX_CHANNELS {
        args.extend(["-ac", "2"].iter().map(OsString::from));
    }
    args.extend(
        ["-c:a", "flac", "-f", "flac", "pipe:1"]
            .iter()
            .map(OsString::from),
    );
    Ok(args)
}

#[cfg(test)]
#[path = "sound_tests.rs"]
mod tests;
