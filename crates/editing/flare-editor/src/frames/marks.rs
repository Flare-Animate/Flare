//! Marking keyframes with a color in the timeline.

use flare_core::Rgba8;

use super::*;

/// Marks every keyframe of `layer` with a frame in `from..=to` with `mark`, or takes their marks
/// off with `None`: one command each, so the batch is one undo step. With `from == to` that is the
/// keyframe holding the frame. `None` when the range is backwards, holds no keyframe, or every
/// keyframe in it is marked that way already, so nothing would change.
pub fn mark_keyframes(
    scene: SceneId,
    layer: &Layer,
    from: u32,
    to: u32,
    mark: Option<Rgba8>,
) -> Option<Vec<Command>> {
    if from > to {
        return None;
    }
    // Compared as the span would store it, so a see-through color asked for again is no change.
    let wanted = FrameSpan::new(0, NonZeroU32::MIN, Content::Empty)
        .with_mark(mark)
        .mark();
    let commands: Vec<Command> = layer
        .spans()
        .iter()
        .filter(|s| s.start() <= to && u64::from(from) < s.end())
        .filter(|s| s.mark() != wanted)
        .map(|s| Command::SetKeyframeMark {
            scene,
            layer: layer.id(),
            start: s.start(),
            mark: wanted,
        })
        .collect();
    (!commands.is_empty()).then_some(commands)
}
