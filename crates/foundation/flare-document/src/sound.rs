//! Sounds: a library of imported audio, and cues that start a sound at a frame of a layer.

use std::sync::Arc;

use flare_core::SoundId;
use thiserror::Error;

/// Most sounds one document may hold.
pub const MAX_SOUNDS: usize = 256;
/// Largest single sound, as the file it was imported from.
pub const MAX_SOUND_BYTES: usize = 64 * 1024 * 1024;
/// Most bytes of sound files in one document.
pub const MAX_TOTAL_SOUND_BYTES: usize = 256 * 1024 * 1024;
/// Most cues one layer may hold.
pub const MAX_CUES_PER_LAYER: usize = 10_000;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SoundError {
    #[error("a sound file is limited to {MAX_SOUND_BYTES} bytes")]
    TooLarge,
    #[error("a sound needs a sample rate, at least one channel and at least one sample")]
    Empty,
    #[error("a layer holds at most {MAX_CUES_PER_LAYER} sound cues")]
    TooManyCues,
}

/// An imported sound: the original file, kept as it was so nothing is lost to re-encoding, and
/// what decoding it showed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sound {
    id: SoundId,
    name: String,
    /// Shared, so a snapshot of the document never copies megabytes of audio.
    data: Arc<[u8]>,
    sample_rate: u32,
    channels: u16,
    /// Samples per channel.
    frames: u64,
}

impl Sound {
    pub fn new(
        id: SoundId,
        name: impl Into<String>,
        data: Vec<u8>,
        sample_rate: u32,
        channels: u16,
        frames: u64,
    ) -> Result<Self, SoundError> {
        if data.len() > MAX_SOUND_BYTES {
            return Err(SoundError::TooLarge);
        }
        if data.is_empty() || sample_rate == 0 || channels == 0 || frames == 0 {
            return Err(SoundError::Empty);
        }
        Ok(Self {
            id,
            name: name.into(),
            data: data.into(),
            sample_rate,
            channels,
            frames,
        })
    }

    pub fn id(&self) -> SoundId {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// The imported file, byte for byte.
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// The same bytes, shared: cheap to hand to another thread.
    pub fn shared_data(&self) -> Arc<[u8]> {
        Arc::clone(&self.data)
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn channels(&self) -> u16 {
        self.channels
    }

    pub fn frames(&self) -> u64 {
        self.frames
    }

    pub fn seconds(&self) -> f64 {
        self.frames as f64 / f64::from(self.sample_rate)
    }
}

/// Starts a sound at a frame of the layer that holds the cue. It plays until it ends, or for as
/// long as its trim says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoundCue {
    pub start: u32,
    pub sound: SoundId,
    /// What of the sound is heard: none of it cut away unless it is trimmed.
    pub trim: SoundTrim,
    /// How much longer (or shorter) the heard part plays than it was recorded, at the same
    /// pitch.
    pub stretch: Stretch,
}

impl SoundCue {
    /// `sound` heard whole from frame `start`.
    pub fn new(start: u32, sound: SoundId) -> Self {
        Self {
            start,
            sound,
            trim: SoundTrim::WHOLE,
            stretch: Stretch::NONE,
        }
    }

    /// The same cue played `stretch` as long.
    #[must_use]
    pub fn stretched(self, stretch: Stretch) -> Self {
        Self { stretch, ..self }
    }

    /// How long the cue plays, in seconds, of a sound `seconds` long: its trimmed part,
    /// stretched.
    pub fn played_seconds(&self, seconds: f64) -> f64 {
        self.trim.heard_seconds(seconds) * self.stretch.factor()
    }

    /// The same cue heard as `trim` says.
    #[must_use]
    pub fn trimmed(self, trim: SoundTrim) -> Self {
        Self { trim, ..self }
    }
}

/// How long a sound plays against how long it was recorded, in percent, with its pitch kept:
/// 200 plays it at half speed over twice the time, 50 in half the time. 100 leaves it as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Stretch(u16);

impl Stretch {
    /// The sound as it was recorded.
    pub const NONE: Self = Self(100);
    /// The shortest and the longest a sound is played, in percent of its length: past these a
    /// stretch keeping the pitch sounds broken.
    pub const LEAST: u16 = 25;
    pub const MOST: u16 = 400;

    /// `percent` of the sound's length, when it is from [`Self::LEAST`] to [`Self::MOST`].
    pub fn new(percent: u16) -> Option<Self> {
        (Self::LEAST..=Self::MOST)
            .contains(&percent)
            .then_some(Self(percent))
    }

    pub fn percent(self) -> u16 {
        self.0
    }

    /// How many times as long the sound plays.
    pub fn factor(self) -> f64 {
        f64::from(self.0) / 100.0
    }

    pub fn is_none(self) -> bool {
        self == Self::NONE
    }
}

impl Default for Stretch {
    fn default() -> Self {
        Self::NONE
    }
}

/// The part of a sound a cue plays, as Animate's Edit Envelope trims it: `skip_ms` milliseconds
/// cut from its beginning, and then at most `length_ms` of it heard (all the rest when `None`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct SoundTrim {
    pub skip_ms: u32,
    pub length_ms: Option<u32>,
}

impl SoundTrim {
    /// The whole sound.
    pub const WHOLE: Self = Self {
        skip_ms: 0,
        length_ms: None,
    };

    /// Where in the sound playing starts, in seconds.
    pub fn skip_seconds(self) -> f64 {
        f64::from(self.skip_ms) / 1000.0
    }

    /// How long of a sound `seconds` long is heard, in seconds: what is left past the cut, no
    /// more than the length kept.
    pub fn heard_seconds(self, seconds: f64) -> f64 {
        let left = (seconds - self.skip_seconds()).max(0.0);
        match self.length_ms {
            Some(ms) => left.min(f64::from(ms) / 1000.0),
            None => left,
        }
    }
}
