//! Sounds treated as part of the frames they play in, as a keyframe's sound is in Animate: a
//! click on a sound's bar and Copy, Cut, Paste or Delete act on the sound as on any frame.

use flare_document::Document;

use super::*;
use crate::timeline_view::sound_frames;

/// The sounds of `layer` heard in any of frames `from..=to` of `document`, first to start first.
pub fn cues_heard(document: &Document, layer: &Layer, from: u32, to: u32) -> Vec<SoundCue> {
    let per_second = document.frame_rate().per_second();
    layer
        .cues()
        .iter()
        .filter(|cue| {
            document.sound(cue.sound).is_some_and(|sound| {
                let heard = cue.trim.heard_seconds(sound.seconds());
                let end = u64::from(cue.start) + sound_frames(heard, per_second).max(1);
                cue.start <= to && u64::from(from) < end
            })
        })
        .copied()
        .collect()
}

/// Copies frames `from..=to` of `layer` as [`copy_frames`] does, and with them every sound heard
/// there: one that started before `from` is copied from the clip's first frame, as Animate copies
/// the sound of the keyframe a frame belongs to. So a click on any frame of a sound's bar copies
/// that sound. `None` when there is nothing there to copy.
pub fn copy_frames_heard(
    document: &Document,
    layer: &Layer,
    from: u32,
    to: u32,
) -> Option<FrameClip> {
    let before: Vec<SoundCue> = cues_heard(document, layer, from, to)
        .into_iter()
        .filter(|c| c.start < from)
        .map(|c| SoundCue { start: 0, ..c })
        .collect();
    let clip = copy_frames(layer, from, to);
    if before.is_empty() {
        return clip;
    }
    let mut clip = match clip {
        Some(clip) => clip,
        None => FrameClip {
            length: NonZeroU32::new(to.checked_sub(from)?.checked_add(1)?)?,
            spans: Vec::new(),
            cues: Vec::new(),
        },
    };
    // A sound that starts on the first frame is the one heard there, over any started before.
    if !clip.cues.iter().any(|c| c.start == 0) {
        // Of those started before, the one that started last is heard on top.
        clip.cues.extend(before.last().copied());
    }
    clip.cues.sort_by_key(|c| c.start);
    Some(clip)
}

/// Takes off `layer` the sounds in frames `from..=to`, leaving the frames as they are, as one undo
/// step: those that start there, or with none, the one heard there that started last (drawn on
/// top, so the one a click on its bar picks). `None` when no sound is heard there.
pub fn remove_sounds(
    document: &Document,
    scene: SceneId,
    layer: &Layer,
    from: u32,
    to: u32,
) -> Option<Vec<Command>> {
    let all = cues_heard(document, layer, from, to);
    let starting: Vec<SoundCue> = all.iter().filter(|c| c.start >= from).copied().collect();
    let heard = if starting.is_empty() {
        all.last().copied().into_iter().collect()
    } else {
        starting
    };
    if heard.is_empty() {
        return None;
    }
    let cues = layer
        .cues()
        .iter()
        .filter(|c| !heard.contains(c))
        .copied()
        .collect();
    Some(vec![Command::SetCues {
        scene,
        layer: layer.id(),
        cues,
    }])
}

/// `cues` with the sounds that started in the frames `clip` lands on (from `at`) taken off and
/// the clip's own put there, as the command that sets them on `layer`; none when that changes
/// nothing.
pub(crate) fn cues_placed(
    scene: SceneId,
    layer: &Layer,
    cues: &[SoundCue],
    at: u32,
    clip: &FrameClip,
) -> Option<Command> {
    let stop = u64::from(at) + u64::from(clip.length.get());
    let mut out: Vec<SoundCue> = cues
        .iter()
        .filter(|c| c.start < at || u64::from(c.start) >= stop)
        .copied()
        .collect();
    for cue in &clip.cues {
        out.push(SoundCue {
            start: at.checked_add(cue.start)?,
            ..*cue
        });
    }
    out.sort_by_key(|c| c.start);
    (out.as_slice() != layer.cues()).then(|| Command::SetCues {
        scene,
        layer: layer.id(),
        cues: out,
    })
}

/// Moves the sound cues after `frame` along with the spans they sit beside, by `delta` frames.
pub(super) fn with_cue_shift(
    layer: &Layer,
    frame: u32,
    delta: i64,
    scene: SceneId,
    mut commands: Vec<Command>,
) -> Option<Vec<Command>> {
    if layer.cues().iter().any(|c| c.start > frame) {
        let cues = layer
            .cues()
            .iter()
            .map(|c| {
                let start = if c.start > frame {
                    u32::try_from(i64::from(c.start) + delta).ok()?
                } else {
                    c.start
                };
                Some(SoundCue { start, ..*c })
            })
            .collect::<Option<Vec<_>>>()?;
        commands.push(Command::SetCues {
            scene,
            layer: layer.id(),
            cues,
        });
    }
    Some(commands)
}
