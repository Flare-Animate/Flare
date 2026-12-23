//! Cutting a sound on the timeline: F3 splits the sound under the playhead in two at that frame,
//! as a razor does in a video editor, so either part can be kept, moved or taken away on its own;
//! and a sound can be taken off its layer without touching the frames around it.

use flare_commands::Command;
use flare_core::{LayerId, SceneId};
use flare_document::{Document, SoundCue, SoundTrim};

use super::MediaRefusal;
use super::audio::{scene_layer, sound_refusal};
use crate::timeline_view::sound_frames;

/// The sound of `layer` heard at `frame`: the last one to start at or before it that still
/// plays there. `None` when none does.
pub fn cue_at(document: &Document, scene: SceneId, layer: LayerId, frame: u32) -> Option<SoundCue> {
    let on = scene_layer(document, scene, layer).ok()?;
    let per_second = document.frame_rate().per_second();
    on.cues().iter().rev().copied().find(|cue| {
        document.sound(cue.sound).is_some_and(|sound| {
            let heard = cue.played_seconds(sound.seconds());
            let end = u64::from(cue.start) + sound_frames(heard, per_second).max(1);
            cue.start <= frame && u64::from(frame) < end
        })
    })
}

/// The commands that split the sound of `layer` heard at `frame` in two, as one undo step: the
/// first part ends where `frame` begins and the second starts on `frame`, from the same moment
/// of the sound, so together they sound as the whole did. Refused when no sound is heard there
/// or the sound starts on that very frame (there is nothing before it to cut away).
pub fn split_cue(
    document: &Document,
    scene: SceneId,
    layer: LayerId,
    frame: u32,
) -> Result<Vec<Command>, MediaRefusal> {
    let on = scene_layer(document, scene, layer)?;
    sound_refusal(on)?;
    let cue = cue_at(document, scene, layer, frame).ok_or(MediaRefusal::NoSoundHere)?;
    if cue.start == frame {
        return Err(MediaRefusal::NoSoundHere);
    }
    let per_second = document.frame_rate().per_second();
    // Rounded down, so the first part's bar ends on the frame before `frame` and never
    // reaches under the second's.
    // What has played by `frame`, in the sound's own time: a stretched sound has gone through
    // less of itself.
    let before_ms =
        (f64::from(frame - cue.start) * 1000.0 / per_second / cue.stretch.factor()).floor();
    let before_ms = u32::try_from(before_ms as u64).unwrap_or(u32::MAX).max(1);
    let first = cue.trimmed(SoundTrim {
        skip_ms: cue.trim.skip_ms,
        length_ms: Some(before_ms),
    });
    let second = SoundCue {
        start: frame,
        sound: cue.sound,
        stretch: cue.stretch,
        trim: SoundTrim {
            skip_ms: cue.trim.skip_ms.saturating_add(before_ms),
            length_ms: cue
                .trim
                .length_ms
                .map(|ms| ms.saturating_sub(before_ms).max(1)),
        },
    };
    let mut cues: Vec<SoundCue> = on
        .cues()
        .iter()
        .filter(|c| c.start != cue.start && c.start != frame)
        .copied()
        .collect();
    cues.push(first);
    cues.push(second);
    cues.sort_by_key(|c| c.start);
    Ok(vec![Command::SetCues { scene, layer, cues }])
}

/// The commands that take the sound starting at `start` off `layer`, leaving its frames and the
/// other sounds as they are, as one undo step.
pub fn remove_cue(
    document: &Document,
    scene: SceneId,
    layer: LayerId,
    start: u32,
) -> Result<Vec<Command>, MediaRefusal> {
    let on = scene_layer(document, scene, layer)?;
    sound_refusal(on)?;
    if !on.cues().iter().any(|c| c.start == start) {
        return Err(MediaRefusal::NoSuchAsset);
    }
    let cues = on
        .cues()
        .iter()
        .filter(|c| c.start != start)
        .copied()
        .collect();
    Ok(vec![Command::SetCues { scene, layer, cues }])
}

#[cfg(test)]
#[path = "sound_cut_tests.rs"]
mod tests;
