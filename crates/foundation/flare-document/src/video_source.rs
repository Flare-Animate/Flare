//! What marks a symbol as a video brought in to draw over: the file its pictures were read from
//! and how many were taken each second. The pictures themselves are the symbol's frames, so the
//! mark adds nothing to draw; it lets the Library list the symbol under Videos and lets the
//! timeline draw its keyframes as a clip. A video read with its sound also names that sound,
//! kept with the document's other sounds; wherever the video's clips are on a timeline, the
//! sound plays in step with them (see [`crate::ClipSound`]).

use flare_core::{FrameRate, SoundId};
use thiserror::Error;

/// The longest file name a video's mark keeps, in characters.
pub const MAX_VIDEO_FILE_CHARS: usize = 256;

/// Why a video's mark was refused.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum VideoSourceError {
    #[error("a video needs the name of the file it came from")]
    NoFile,
    #[error("a video's file name is longer than {MAX_VIDEO_FILE_CHARS} characters")]
    FileTooLong,
}

/// The file a video symbol's pictures came from and the rate they were taken at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoSource {
    file: String,
    rate: FrameRate,
    sound: Option<SoundId>,
}

impl VideoSource {
    /// `file` is the name the video had (not a path to read again), trimmed.
    pub fn new(file: &str, rate: FrameRate) -> Result<Self, VideoSourceError> {
        let file = file.trim();
        if file.is_empty() {
            return Err(VideoSourceError::NoFile);
        }
        if file.chars().count() > MAX_VIDEO_FILE_CHARS {
            return Err(VideoSourceError::FileTooLong);
        }
        Ok(Self {
            file: file.to_owned(),
            rate,
            sound: None,
        })
    }

    /// The same mark with the video's sound, which must be one of the document's sounds.
    #[must_use]
    pub fn with_sound(mut self, sound: Option<SoundId>) -> Self {
        self.sound = sound;
        self
    }

    /// The video's sound, when it was read with one: its start is the video's first picture.
    pub fn sound(&self) -> Option<SoundId> {
        self.sound
    }

    /// The file's name, as it was when the video was read.
    pub fn file(&self) -> &str {
        &self.file
    }

    /// The pictures taken from each second of the video, one to a frame of the symbol.
    pub fn rate(&self) -> FrameRate {
        self.rate
    }
}

impl crate::Symbol {
    /// The same symbol marked as a video's pictures, or unmarked with `None`.
    #[must_use]
    pub fn with_video(mut self, video: Option<VideoSource>) -> Self {
        self.video = video;
        self
    }

    /// Where the symbol's pictures came from, when it is a video.
    pub fn video(&self) -> Option<&VideoSource> {
        self.video.as_ref()
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;

    fn rate() -> FrameRate {
        FrameRate::new(24, 1).expect("rate")
    }

    #[test]
    fn keeps_the_trimmed_name_and_rate() {
        let source = VideoSource::new("  walk.mp4 ", rate()).expect("source");
        assert_eq!(source.file(), "walk.mp4");
        assert_eq!(source.rate(), rate());
    }

    #[test]
    fn refuses_a_blank_or_overlong_name() {
        assert_eq!(
            VideoSource::new("  ", rate()),
            Err(VideoSourceError::NoFile)
        );
        let long = "a".repeat(MAX_VIDEO_FILE_CHARS + 1);
        assert_eq!(
            VideoSource::new(&long, rate()),
            Err(VideoSourceError::FileTooLong)
        );
        let longest = "a".repeat(MAX_VIDEO_FILE_CHARS);
        assert!(VideoSource::new(&longest, rate()).is_ok());
    }
}
