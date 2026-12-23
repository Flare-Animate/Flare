//! Dragging one keyframe along its own layer, as in Animate: the keyframe moves and the frames it
//! leaves are held by the keyframe before it, so no gap opens behind it.

use super::*;

/// Moves the keyframe of `layer` that starts at `start` so it starts at `to`, on the same layer.
///
/// Within its own frames or the frames of the keyframe just before it, only the boundary moves:
/// the keyframe keeps its end and the one before it is held up to the new start. Farther, the
/// keyframe moves whole and replaces the frames it lands on, as [`drop_span`] does, and the frames
/// it leaves are held by the keyframe before it up to the next keyframe. One batch, so one undo step.
///
/// `None` when no keyframe starts at `start`, it would not move, or it would run past the largest
/// frame number.
pub fn move_keyframe(scene: SceneId, layer: &Layer, start: u32, to: u32) -> Option<Vec<Command>> {
    if start == to {
        return None;
    }
    let spans = layer.spans();
    let at = spans.iter().position(|s| s.start() == start)?;
    let moved = &spans[at];
    let end = moved.end();
    let before = at
        .checked_sub(1)
        .filter(|&p| spans[p].end() == u64::from(start));
    let mut out: Vec<FrameSpan> = Vec::with_capacity(spans.len() + 2);
    let inside_own = to > start && u64::from(to) < end;
    let inside_before = to < start && before.is_some_and(|p| to > spans[p].start());
    if inside_own || inside_before {
        let rest = u32::try_from(end - u64::from(to)).ok()?;
        for (i, s) in spans.iter().enumerate() {
            if Some(i) == before {
                out.push(retime(s, s.start(), to - s.start())?);
            } else if i == at {
                out.push(retime(s, to, rest)?);
            } else {
                out.push(s.clone());
            }
        }
        return Some(with_cue_moved(scene, layer, start, to, out));
    }
    let stop = u64::from(to) + u64::from(moved.duration().get());
    if stop > u64::from(u32::MAX) {
        return None;
    }
    let others: Vec<FrameSpan> = spans
        .iter()
        .filter(|s| s.start() != start)
        .cloned()
        .collect();
    out = cleared(&others, to, stop)?;
    out.push(shifted(moved, to)?);
    out.sort_by_key(FrameSpan::start);
    // The frames the keyframe left are held by the one before it, up to whatever now follows,
    // but never past where the keyframe used to end.
    if let Some(p) = before {
        let held = spans[p].start();
        if let Some(i) = out.iter().position(|s| s.start() == held) {
            let next = out
                .get(i + 1)
                .map_or(end, |n| u64::from(n.start()).min(end));
            if next > out[i].end() {
                let length = u32::try_from(next - u64::from(held)).ok()?;
                out[i] = retime(&out[i], held, length)?;
            }
        }
    }
    Some(with_cue_moved(scene, layer, start, to, out))
}

/// The commands that give `layer` the spans `out`, with the sound that started on the moved
/// keyframe's first frame (`start`) moved along to `to`: a keyframe's sound goes with it.
fn with_cue_moved(
    scene: SceneId,
    layer: &Layer,
    start: u32,
    to: u32,
    out: Vec<FrameSpan>,
) -> Vec<Command> {
    let mut commands = replace_spans(scene, layer, out);
    if layer.cues().iter().any(|c| c.start == start) {
        let mut cues: Vec<SoundCue> = layer
            .cues()
            .iter()
            .filter(|c| c.start != to)
            .map(|c| {
                if c.start == start {
                    SoundCue { start: to, ..*c }
                } else {
                    *c
                }
            })
            .collect();
        cues.sort_by_key(|c| c.start);
        commands.push(Command::SetCues {
            scene,
            layer: layer.id(),
            cues,
        });
    }
    commands
}
