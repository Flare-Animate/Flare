//! Timeline frame operations (insert/remove frames, keyframes, blank keyframes).
//!
//! Each function turns the current layer plus a frame number into a command batch, or
//! `None` when the operation does not apply there (so callers can leave the document
//! alone). Operations rebuild the layer's span list, which keeps them easy to reason
//! about: spans stay sorted, non-overlapping, and later content shifts as a unit.

use std::num::NonZeroU32;

use flare_core::{InstanceId, SceneId, ShapeId};
use flare_document::{BitmapInstance, Content, FrameSpan, Instance, Layer, Shape, SoundCue};

use flare_commands::Command;

/// Content for a new keyframe copied from `content`: same artwork, fresh identities so
/// IDs stay unique across the document.
pub(crate) fn duplicate_content(content: &Content) -> Option<Content> {
    duplicate(content)
}

fn duplicate(content: &Content) -> Option<Content> {
    Some(match content {
        Content::Empty => Content::Empty,
        Content::Camera(c) => Content::Camera(*c),
        // A new pose of the same rig: the joints carry the same instances in every keyframe.
        Content::Armature(a) => Content::Armature(a.clone()),
        Content::Bitmap(b) => Content::Bitmap(
            BitmapInstance::new(InstanceId::new(), b.bitmap(), b.transform())
                .with_opacity(b.opacity()),
        ),
        Content::Instance(i) => Content::Instance(
            Instance::new(InstanceId::new(), i.symbol(), i.transform())
                .with_playback(i.playback())
                .with_deformer(i.deformer().cloned())
                .with_silent(i.silent())
                .with_pivot(i.pivot()),
        ),
        Content::Shape(s) => {
            let copy = Shape::new(ShapeId::new(), s.path().to_vec(), s.fill()).ok()?;
            Content::Shape(copy.painted_like(s).text_like(s))
        }
    })
}

fn span(start: u32, duration: u32, content: Content, like: &FrameSpan) -> Option<FrameSpan> {
    let duration = NonZeroU32::new(duration)?;
    Some(FrameSpan::new(start, duration, content).with_motion_of(like))
}

/// Empty frames, with no motion.
fn empty_frames(start: u32, duration: u32) -> Option<FrameSpan> {
    Some(FrameSpan::new(
        start,
        NonZeroU32::new(duration)?,
        Content::Empty,
    ))
}

/// `like` over other frames, with all its elements and its motion.
pub(crate) fn retime(like: &FrameSpan, start: u32, duration: u32) -> Option<FrameSpan> {
    Some(like.retimed(start, NonZeroU32::new(duration)?))
}

/// `like` over other frames with a copy of every element, each with an identity of its own.
fn fresh(like: &FrameSpan, start: u32, duration: u32) -> Option<FrameSpan> {
    let copies = like.elements().map(duplicate).collect::<Option<Vec<_>>>()?;
    retime(like, start, duration)?.with_elements(copies).ok()?
}

/// Replaces a layer's whole span list. Removals come first, so every step is valid.
pub(crate) fn replace_spans(scene: SceneId, layer: &Layer, new: Vec<FrameSpan>) -> Vec<Command> {
    let removals = layer.spans().iter().map(|old| Command::RemoveSpan {
        scene,
        layer: layer.id(),
        start: old.start(),
    });
    let inserts = new.into_iter().map(|span| Command::InsertSpan {
        scene,
        layer: layer.id(),
        span,
    });
    removals.chain(inserts).collect()
}

fn shifted(span: &FrameSpan, start: u32) -> Option<FrameSpan> {
    Some(span.retimed(start, span.duration()))
}

/// A run of frames lifted from a layer: its spans and the sounds that start in them, relative to
/// the first frame copied. A sound goes with its frames, as a keyframe's sound does in Animate.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameClip {
    length: NonZeroU32,
    spans: Vec<FrameSpan>,
    cues: Vec<SoundCue>,
}

impl FrameClip {
    /// How many frames the clip covers, gaps included.
    pub fn length(&self) -> u32 {
        self.length.get()
    }

    pub fn spans(&self) -> &[FrameSpan] {
        &self.spans
    }

    /// The sounds that start in the clip, each from the clip's first frame.
    pub fn cues(&self) -> &[SoundCue] {
        &self.cues
    }
}

/// Copies frames `start..=end` of `layer`, with the sounds that start in them. Spans the range
/// cuts through are cut to it, and a tween that loses its target by the cut is dropped. `None`
/// when the range is empty or backwards, or holds neither a span nor the start of a sound.
pub fn copy_frames(layer: &Layer, start: u32, end: u32) -> Option<FrameClip> {
    if start > end {
        return None;
    }
    let stop = u64::from(end) + 1;
    let mut spans = Vec::new();
    for s in layer.spans() {
        let (from, to) = (
            u64::from(s.start()).max(u64::from(start)),
            s.end().min(stop),
        );
        if from >= to {
            continue;
        }
        let cut_end = s.end() > stop;
        let piece = s.retimed(
            u32::try_from(from - u64::from(start)).ok()?,
            NonZeroU32::new(u32::try_from(to - from).ok()?)?,
        );
        spans.push(if cut_end { piece.held() } else { piece });
    }
    let cues: Vec<SoundCue> = layer
        .cues()
        .iter()
        .filter(|c| (start..=end).contains(&c.start))
        .map(|c| SoundCue {
            start: c.start - start,
            ..*c
        })
        .collect();
    if spans.is_empty() && cues.is_empty() {
        return None;
    }
    let length = NonZeroU32::new(end.checked_sub(start)?.checked_add(1)?)?;
    Some(FrameClip {
        length,
        spans,
        cues,
    })
}

/// Pastes `clip` over the frames starting at `at`, replacing what is there and leaving the rest of
/// the layer where it is. A span the pasted range cuts through keeps its two ends, the far one
/// with fresh identities, and every pasted span gets its own so IDs stay unique. `None` when the
/// range would run past the largest frame number.
pub fn paste_frames(
    scene: SceneId,
    layer: &Layer,
    at: u32,
    clip: &FrameClip,
) -> Option<Vec<Command>> {
    let stop = u64::from(at) + u64::from(clip.length.get());
    if stop > u64::from(u32::MAX) {
        return None;
    }
    let mut out = cleared(layer.spans(), at, stop)?;
    for pasted in &clip.spans {
        out.push(fresh(
            pasted,
            at.checked_add(pasted.start())?,
            pasted.duration().get(),
        )?);
    }
    out.sort_by_key(FrameSpan::start);
    let mut commands = if out.as_slice() == layer.spans() {
        Vec::new()
    } else {
        replace_spans(scene, layer, out)
    };
    commands.extend(cues_placed(scene, layer, layer.cues(), at, clip));
    Some(commands)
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

/// `spans` with the frames from `at` up to `stop` emptied: a span inside goes, and one the range
/// cuts through keeps its two ends, the far one with fresh identities so IDs stay unique.
pub(crate) fn cleared(spans: &[FrameSpan], at: u32, stop: u64) -> Option<Vec<FrameSpan>> {
    let mut out = Vec::with_capacity(spans.len() + 2);
    for s in spans {
        if s.end() <= u64::from(at) || u64::from(s.start()) >= stop {
            out.push(s.clone());
            continue;
        }
        if s.start() < at {
            out.push(retime(s, s.start(), at - s.start())?);
        }
        if s.end() > stop {
            let from = u32::try_from(stop).ok()?;
            let rest = u32::try_from(s.end() - stop).ok()?;
            out.push(fresh(s, from, rest)?);
        }
    }
    Some(out)
}

/// Moves the sound cues after `frame` along with the spans they sit beside, by `delta` frames.
fn with_cue_shift(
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

/// Insert Frame (F5): lengthens the span at `frame` by one and shifts later spans right.
/// Past the end of the layer it extends the last span to cover `frame`.
pub fn insert_frame(scene: SceneId, layer: &Layer, frame: u32) -> Option<Vec<Command>> {
    let spans = layer.spans();
    let mut out = Vec::with_capacity(spans.len());
    if let Some(at) = spans
        .iter()
        .position(|s| s.start() <= frame && u64::from(frame) < s.end())
    {
        for (i, s) in spans.iter().enumerate() {
            out.push(match i.cmp(&at) {
                std::cmp::Ordering::Less => s.clone(),
                std::cmp::Ordering::Equal => {
                    retime(s, s.start(), s.duration().get().checked_add(1)?)?
                }
                std::cmp::Ordering::Greater => shifted(s, s.start().checked_add(1)?)?,
            });
        }
    } else {
        let Some(last) = spans.last() else {
            // A layer with no frames yet (a new layer, or one that holds only a sound) gets
            // blank frames from the first to `frame`, as Animate's empty layer does. Its sounds
            // stay where they are: nothing was inserted before them.
            return Some(replace_spans(
                scene,
                layer,
                vec![empty_frames(0, frame.checked_add(1)?)?],
            ));
        };
        if u64::from(frame) < last.end() {
            return None; // inside a gap between spans
        }
        let grown = frame.checked_add(1)?.checked_sub(last.start())?;
        out.extend(spans[..spans.len() - 1].iter().cloned());
        out.push(retime(last, last.start(), grown)?);
    }
    with_cue_shift(layer, frame, 1, scene, replace_spans(scene, layer, out))
}

/// Remove Frame (Shift+F5): shortens the span at `frame` by one and shifts later spans
/// left. A one-frame span disappears. On an empty frame between keyframes the empty frame goes,
/// and what follows moves up to close the gap.
pub fn remove_frame(scene: SceneId, layer: &Layer, frame: u32) -> Option<Vec<Command>> {
    let spans = layer.spans();
    let Some(at) = spans
        .iter()
        .position(|s| s.start() <= frame && u64::from(frame) < s.end())
    else {
        return remove_frames(scene, layer, frame, frame);
    };
    let mut out = Vec::with_capacity(spans.len());
    for (i, s) in spans.iter().enumerate() {
        match i.cmp(&at) {
            std::cmp::Ordering::Less => out.push(s.clone()),
            std::cmp::Ordering::Equal => {
                if s.duration().get() > 1 {
                    out.push(retime(s, s.start(), s.duration().get() - 1)?);
                }
            }
            std::cmp::Ordering::Greater => out.push(shifted(s, s.start() - 1)?),
        }
    }
    with_cue_shift(layer, frame, -1, scene, replace_spans(scene, layer, out))
}

/// Splits the span at `frame` so a new keyframe starts there with `content` for the new
/// part. On an empty frame, past the end of the layer or in a gap between keyframes, the span
/// before is held up to `frame` first, and the new keyframe lasts up to the next one (one frame
/// past the end).
fn split_at(scene: SceneId, layer: &Layer, frame: u32, blank: bool) -> Option<Vec<Command>> {
    let spans = layer.spans();
    // The new part: nothing for a blank keyframe, else a copy of everything the span holds. It is
    // a keyframe of its own, so it starts unmarked.
    let make = |from: &FrameSpan, start: u32, duration: u32| {
        if blank {
            span(start, duration, Content::Empty, from)
        } else {
            fresh(from, start, duration)
        }
        .map(|s| s.with_mark(None))
    };
    let mut out = Vec::with_capacity(spans.len() + 1);
    if let Some(at) = spans
        .iter()
        .position(|s| s.start() <= frame && u64::from(frame) < s.end())
    {
        let target = &spans[at];
        if target.start() == frame {
            return None; // already a keyframe
        }
        out.extend(spans[..at].iter().cloned());
        out.push(retime(target, target.start(), frame - target.start())?);
        let rest = u32::try_from(target.end() - u64::from(frame)).ok()?;
        out.push(make(target, frame, rest)?);
        out.extend(spans[at + 1..].iter().cloned());
    } else {
        // Nothing before the first keyframe to hold or copy.
        let before = spans.iter().rposition(|s| s.end() <= u64::from(frame))?;
        let held = &spans[before];
        let length = spans
            .get(before + 1)
            .map_or(Some(1), |next| next.start().checked_sub(frame))?;
        out.extend(spans[..before].iter().cloned());
        out.push(retime(
            held,
            held.start(),
            frame.checked_sub(held.start())?,
        )?);
        out.push(make(held, frame, length)?);
        out.extend(spans[before + 1..].iter().cloned());
    }
    Some(replace_spans(scene, layer, out))
}

/// Insert Keyframe (F6): a new keyframe at `frame` holding a copy of the current content.
pub fn insert_keyframe(scene: SceneId, layer: &Layer, frame: u32) -> Option<Vec<Command>> {
    split_at(scene, layer, frame, false)
}

/// Convert to Keyframes: the span holding `frame` becomes one keyframe per frame, each a copy
/// with its own identities. `None` when no span holds `frame`, it is only one frame long, or it
/// is tweened (the in-between positions are not baked in).
pub fn convert_to_keyframes(scene: SceneId, layer: &Layer, frame: u32) -> Option<Vec<Command>> {
    let target = layer
        .spans()
        .iter()
        .find(|s| s.start() <= frame && u64::from(frame) < s.end())?;
    if target.duration().get() < 2 || target.tween() != flare_document::Tween::None {
        return None;
    }
    let mut out: Vec<FrameSpan> = layer
        .spans()
        .iter()
        .filter(|s| s.start() != target.start())
        .cloned()
        .collect();
    out.push(retime(target, target.start(), 1)?);
    for offset in 1..target.duration().get() {
        out.push(fresh(target, target.start().checked_add(offset)?, 1)?.with_mark(None));
    }
    out.sort_by_key(FrameSpan::start);
    Some(replace_spans(scene, layer, out))
}

/// Insert Blank Keyframe (F7): a new keyframe at `frame` with nothing in it.
pub fn insert_blank_keyframe(scene: SceneId, layer: &Layer, frame: u32) -> Option<Vec<Command>> {
    split_at(scene, layer, frame, true)
}

/// Clear Keyframe (Shift+F6): the keyframe starting at `frame` is absorbed by the span
/// before it when adjacent, otherwise it becomes an empty span.
pub fn clear_keyframe(scene: SceneId, layer: &Layer, frame: u32) -> Option<Vec<Command>> {
    let mut out: Vec<FrameSpan> = layer.spans().to_vec();
    clear_in(&mut out, frame)?;
    Some(replace_spans(scene, layer, out))
}

/// [`clear_keyframe`] on a list of spans in order, so several can be cleared in one batch.
pub(crate) fn clear_in(out: &mut Vec<FrameSpan>, frame: u32) -> Option<()> {
    let at = out.iter().position(|s| s.start() == frame)?;
    let target = out.remove(at);
    match at.checked_sub(1).map(|p| &out[p]) {
        Some(prev) if prev.end() == u64::from(target.start()) => {
            let merged = retime(
                prev,
                prev.start(),
                prev.duration().get().checked_add(target.duration().get())?,
            )?;
            out[at - 1] = merged;
        }
        _ => out.insert(
            at,
            span(
                target.start(),
                target.duration().get(),
                Content::Empty,
                &target,
            )?,
        ),
    }
    Some(())
}

/// Whether `candidate` (start, end) would overlap any span of `layer` other than the one
/// starting at `skip`.
pub(crate) fn collides(layer: &Layer, skip: u32, start: u32, end: u64) -> bool {
    layer
        .spans()
        .iter()
        .filter(|other| other.start() != skip)
        .any(|other| u64::from(start) < other.end() && u64::from(other.start()) < end)
}

/// Drags the span starting at `from` so it starts at `to`, keeping its length. `None` when
/// there is no such span, nothing changes, the move would overlap a neighbour or run past
/// the largest frame number.
pub fn move_span(scene: SceneId, layer: &Layer, from: u32, to: u32) -> Option<Vec<Command>> {
    if from == to {
        return None;
    }
    let old = layer.spans().iter().find(|s| s.start() == from)?;
    let end = u64::from(to) + u64::from(old.duration().get());
    if end > u64::from(u32::MAX) || collides(layer, from, to, end) {
        return None;
    }
    Some(vec![
        Command::RemoveSpan {
            scene,
            layer: layer.id(),
            start: from,
        },
        Command::InsertSpan {
            scene,
            layer: layer.id(),
            span: shifted(old, to)?,
        },
    ])
}

/// Drags the end of the span starting at `from` so it lasts `duration` frames. `None` when
/// there is no such span, the length is zero or unchanged, or it would overlap the next span.
pub fn resize_span(
    scene: SceneId,
    layer: &Layer,
    from: u32,
    duration: u32,
) -> Option<Vec<Command>> {
    let old = layer.spans().iter().find(|s| s.start() == from)?;
    if duration == 0 || duration == old.duration().get() {
        return None;
    }
    let end = u64::from(from) + u64::from(duration);
    if end > u64::from(u32::MAX) || collides(layer, from, from, end) {
        return None;
    }
    Some(vec![
        Command::RemoveSpan {
            scene,
            layer: layer.id(),
            start: from,
        },
        Command::InsertSpan {
            scene,
            layer: layer.id(),
            span: retime(old, from, duration)?,
        },
    ])
}

mod drop;
mod keyframe_move;
mod marks;
mod moves;
mod ranges;
mod sounds;
pub use drop::drop_span;
pub use keyframe_move::move_keyframe;
pub use marks::mark_keyframes;
pub use moves::{FramePlacement, place_frames};
pub use ranges::{ReverseRefusal, clear_keyframes, remove_frames, reverse_frames};
pub use sounds::{copy_frames_heard, cues_heard, remove_sounds};

#[cfg(test)]
mod drop_tests;
#[cfg(test)]
mod element_tests;
#[cfg(test)]
mod keyframe_move_tests;
#[cfg(test)]
mod mark_tests;
#[cfg(test)]
mod move_tests;
#[cfg(test)]
mod tests;
