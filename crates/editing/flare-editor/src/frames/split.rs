//! A new keyframe made by splitting a layer's frames (F6 and F7).

use flare_commands::Command;
use flare_core::SceneId;
use flare_document::{Content, FrameSpan, Layer};

use super::{empty_frames, fresh, replace_spans, retime, span};

/// Splits the span at `frame` so a new keyframe starts there with `content` for the new
/// part. On an empty frame, past the end of the layer or in a gap between keyframes, the span
/// before is held up to `frame` first, and the new keyframe lasts up to the next one (one frame
/// past the end).
pub(super) fn split_at(
    scene: SceneId,
    layer: &Layer,
    frame: u32,
    blank: bool,
) -> Option<Vec<Command>> {
    let out = split_spans(layer.spans(), frame, blank)?;
    Some(replace_spans(scene, layer, out))
}

/// The most frames one Insert Keyframe on a selection turns into keyframes; the selection is far
/// shorter in practice, and this keeps one key press from building a runaway batch.
pub const MAX_KEYFRAMES_AT_ONCE: u32 = 10_000;

/// Insert Keyframe (F6) on frames `from..=to` of `layer`: each of them that is not a keyframe yet
/// becomes one, a copy of what it showed, as Animate does with frames selected. `None` when every
/// one is a keyframe already.
pub fn insert_keyframes(scene: SceneId, layer: &Layer, from: u32, to: u32) -> Option<Vec<Command>> {
    let to = to.min(from.saturating_add(MAX_KEYFRAMES_AT_ONCE - 1));
    let mut spans = layer.spans().to_vec();
    let mut changed = false;
    for frame in from..=to {
        if let Some(split) = split_spans(&spans, frame, false) {
            spans = split;
            changed = true;
        }
    }
    changed.then(|| replace_spans(scene, layer, spans))
}

/// [`split_at`] on a list of spans in order, so several frames can be split in one batch.
fn split_spans(spans: &[FrameSpan], frame: u32, blank: bool) -> Option<Vec<FrameSpan>> {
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
    } else if let Some(first) = spans.first().filter(|s| s.start() > frame) {
        // Before the first keyframe, or on a layer with none: as in Animate, empty frames are
        // made from the layer's start up to `frame`, and the new keyframe, with nothing to copy,
        // lasts up to the first keyframe.
        if frame > 0 {
            out.push(empty_frames(0, frame)?);
        }
        out.push(empty_frames(frame, first.start() - frame)?);
        out.extend(spans.iter().cloned());
    } else if spans.is_empty() {
        // An empty layer: the new keyframe lasts one frame.
        if frame > 0 {
            out.push(empty_frames(0, frame)?);
        }
        out.push(empty_frames(frame, 1)?);
    } else {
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
    Some(out)
}
