//! Layer depth in XFL: each keyframe's `frameZDepth`.
//!
//! A negative depth is in front of the stage and a positive one behind it, as in Flare. Animate
//! tweens a keyframe's depth across a classic motion tween only, to the next keyframe's value;
//! otherwise the keyframe holds its value. Flare's depth keys reproduce both: a motion tween is
//! the line between two keys, and a held keyframe gets a second key on its last frame so the
//! depth does not travel into the next keyframe. The layout is the `frameZDepth` attribute as
//! read by fla-viewer (MIT); see docs/FLASH-FORMATS.md.

use flare_document::{DepthKey, MAX_DEPTH, MIN_DEPTH};

use super::*;

impl Importer {
    /// The depth a keyframe's `frameZDepth` gives. A value that is not a number reads as 0, and
    /// one beyond the range Flare keeps is held at its limit; both are reported.
    pub(super) fn frame_depth(&mut self, text: &str, place: &str) -> f64 {
        match text.trim().parse::<f64>() {
            Ok(z) if z.is_finite() => {
                if !(MIN_DEPTH..=MAX_DEPTH).contains(&z) {
                    self.note(
                        Severity::Warning,
                        place,
                        format!("layer depth {z} is outside {MIN_DEPTH} to {MAX_DEPTH}; it was held at the limit"),
                    );
                }
                z
            }
            _ => {
                self.note(
                    Severity::Unsupported,
                    place,
                    format!("layer depth {text:?} is not a number; it was read as 0"),
                );
                0.0
            }
        }
    }
}

/// One keyframe's depth, as the file has it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Mark {
    pub(crate) start: u32,
    pub(crate) duration: u32,
    /// Whether the keyframe is a motion tween that reaches the keyframe after it.
    pub(crate) motion: bool,
    pub(crate) depth: f64,
}

/// The depth keys that reproduce `marks`, in frame order. A layer with no depth anywhere keeps
/// no keys. Keys never share a frame: a key is dropped when it would not move forward.
pub(crate) fn depth_keys(mut marks: Vec<Mark>) -> Vec<DepthKey> {
    if marks.iter().all(|mark| mark.depth == 0.0) {
        return Vec::new();
    }
    marks.sort_by_key(|mark| mark.start);
    let mut keys: Vec<DepthKey> = Vec::with_capacity(marks.len() * 2);
    for (index, mark) in marks.iter().enumerate() {
        let end = mark.start.saturating_add(mark.duration);
        // A motion tween only counts when the next keyframe starts where this one ends.
        let linked = marks.get(index + 1).is_some_and(|next| next.start == end);
        push(&mut keys, mark.start, mark.depth);
        if !(mark.motion && linked) && mark.duration > 1 {
            push(&mut keys, end - 1, mark.depth);
        }
    }
    keys
}

fn push(keys: &mut Vec<DepthKey>, frame: u32, depth: f64) {
    if keys.last().is_none_or(|last| last.frame() < frame) {
        keys.push(DepthKey::new(frame, depth));
    }
}

#[cfg(test)]
#[path = "depth_tests.rs"]
mod tests;
