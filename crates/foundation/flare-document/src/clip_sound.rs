//! The sound of a video clip: a keyframe that shows a video read with its sound plays that sound
//! in step with its pictures. Nothing on the layer says so; it follows from the clip, so moving
//! the clip, trimming either end or starting it further in (its first frame) moves, shortens or
//! skips into the sound with it, and the two never drift apart. Playback and exports ask here.

use flare_core::SoundId;

use crate::{Content, Document, Layer, PlayMode, Timeline};

/// The stretch of a video's sound one clip plays.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipSound {
    /// The timeline frame the clip, and so its sound, starts on.
    pub start: u32,
    /// How many frames the clip lasts.
    pub frames: u32,
    pub sound: SoundId,
    /// How far into the sound the clip's first frame is, in seconds: the clip's first picture is
    /// that far into the video.
    pub from_seconds: f64,
}

impl ClipSound {
    /// Where in the sound to start, and for how long to play, to be heard from timeline frame
    /// `frame` (the clip's first frame when it starts later) at `fps` frames a second. `None`
    /// once the clip has ended.
    pub fn heard_from(&self, frame: u32, fps: f64) -> Option<(f64, f64)> {
        let end = u64::from(self.start) + u64::from(self.frames);
        let from = frame.max(self.start);
        if u64::from(from) >= end || fps.is_nan() || fps <= 0.0 {
            return None;
        }
        let into = f64::from(from - self.start) / fps;
        let left = (end - u64::from(from)) as f64 / fps;
        Some((self.from_seconds + into, left))
    }
}

impl Document {
    /// The sound every video clip of `timeline` plays, top layer first, each with its layer. A
    /// clip shown as one still frame, or played backwards, plays no sound.
    pub fn clip_sounds<'a>(&'a self, timeline: &'a Timeline) -> Vec<(&'a Layer, ClipSound)> {
        let mut out = Vec::new();
        for layer in timeline.layers() {
            for span in layer.spans() {
                let Content::Instance(instance) = span.content() else {
                    continue;
                };
                let Some(video) = self.symbol(instance.symbol()).and_then(|s| s.video()) else {
                    continue;
                };
                let Some(sound) = video.sound() else { continue };
                let playback = instance.playback();
                if !matches!(playback.mode, PlayMode::PlayOnce | PlayMode::Loop) {
                    continue;
                }
                out.push((
                    layer,
                    ClipSound {
                        start: span.start(),
                        frames: span.duration().get(),
                        sound,
                        from_seconds: f64::from(playback.first_frame) / video.rate().per_second(),
                    },
                ));
            }
        }
        out
    }

    /// The sounds the document's videos play.
    pub fn video_sounds(&self) -> impl Iterator<Item = SoundId> + '_ {
        self.symbols()
            .iter()
            .filter_map(|s| s.video().and_then(crate::VideoSource::sound))
    }
}

#[cfg(test)]
#[path = "clip_sound_tests.rs"]
mod tests;
