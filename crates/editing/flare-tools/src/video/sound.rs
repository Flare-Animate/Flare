//! A video's sound, kept with its pictures: read as a file by ffmpeg, checked by decoding it,
//! and added to the document's sounds, where the video's mark names it. A sound that cannot be
//! kept never stops the pictures coming in; the import says why it was left out instead.

use flare_core::SoundId;
use flare_document::{Document, MAX_SOUNDS, MAX_TOTAL_SOUND_BYTES, Sound};

use super::Plan;

/// The sound read with a video's pictures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Soundtrack {
    /// The sound as a file ffmpeg wrote.
    Read(Vec<u8>),
    /// The video has no sound.
    Silent,
    /// The sound was not read, and why.
    LeftOut(String),
}

/// What became of a video's sound.
#[derive(Debug, Clone, PartialEq)]
pub enum SoundOutcome {
    /// Kept as one of the document's sounds, this long.
    Kept { sound: SoundId, seconds: f64 },
    /// The video has no sound.
    Silent,
    /// Left out, and why.
    LeftOut(String),
}

impl SoundOutcome {
    pub fn sound(&self) -> Option<SoundId> {
        match self {
            Self::Kept { sound, .. } => Some(*sound),
            _ => None,
        }
    }

    /// Why the sound was left out, when it was.
    pub fn left_out(&self) -> Option<&str> {
        match self {
            Self::LeftOut(why) => Some(why),
            _ => None,
        }
    }
}

/// Why the video's sound should not be read for `plan`, when it should not: pictures taken at
/// another rate than the document plays them change the video's speed, and the sound would not
/// keep in step with them.
pub fn sound_refusal(plan: &Plan) -> Option<String> {
    (!plan.keeps_timing()).then(|| {
        format!(
            "the pictures play at {:.2} times the video's speed, so its sound would not keep in step; take them at the document's rate to keep it",
            plan.speed
        )
    })
}

/// The sound to add for `soundtrack`, called `name`, and what became of it.
pub(super) fn keep(
    document: &Document,
    name: &str,
    soundtrack: Soundtrack,
) -> (Option<Sound>, SoundOutcome) {
    let bytes = match soundtrack {
        Soundtrack::Silent => return (None, SoundOutcome::Silent),
        Soundtrack::LeftOut(why) => return (None, SoundOutcome::LeftOut(why)),
        Soundtrack::Read(bytes) => bytes,
    };
    let left_out = |why: String| (None, SoundOutcome::LeftOut(why));
    if document.sounds().len() >= MAX_SOUNDS {
        return left_out(format!("the document holds {MAX_SOUNDS} sounds already"));
    }
    let held: usize = document.sounds().iter().map(|s| s.data().len()).sum();
    if held.saturating_add(bytes.len()) > MAX_TOTAL_SOUND_BYTES {
        return left_out(format!(
            "its {} MB would go past the {} MB of sound a document holds",
            super::megabytes(bytes.len() as u64),
            super::megabytes(MAX_TOTAL_SOUND_BYTES as u64)
        ));
    }
    let audio = match flare_audio::decode(&bytes) {
        Ok(audio) => audio,
        Err(e) => return left_out(format!("it could not be read: {e}")),
    };
    let seconds = audio.seconds();
    match Sound::new(
        SoundId::new(),
        name,
        bytes,
        audio.sample_rate(),
        audio.channels(),
        audio.frames() as u64,
    ) {
        Ok(sound) => {
            let id = sound.id();
            (Some(sound), SoundOutcome::Kept { sound: id, seconds })
        }
        Err(e) => left_out(e.to_string()),
    }
}
