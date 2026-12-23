//! Unfreeze Effects: the keyframes a frozen run replaced go back in its place.

use std::collections::HashMap;

use flare_commands::Command;
use flare_core::{BitmapId, SceneId};
use flare_document::{Content, Document, FrameSpan, Frozen};

use super::{FreezeError, FreezeTarget};
use crate::common::scene_timeline;
use crate::magic_wand::uses;

/// The runs of frozen keyframes in `spans`, as index ranges. A run begins at a keyframe that
/// keeps originals, unless it keeps the very same as the run before it (a split of that run's
/// first keyframe), and goes on over the frozen keyframes after it. A frozen keyframe with no
/// first before it makes a run of its own, with nothing to put back.
fn runs(spans: &[FrameSpan]) -> Vec<std::ops::Range<usize>> {
    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
    let mut head: Option<&Frozen> = None;
    for (index, span) in spans.iter().enumerate() {
        let Some(frozen) = span.frozen() else {
            head = None;
            continue;
        };
        let joins = match head {
            Some(first) => !frozen.is_first() || frozen == first,
            None => false,
        };
        let touches = out.last().is_some_and(|r| r.end == index);
        if joins && touches {
            if let Some(last) = out.last_mut() {
                last.end = index + 1;
            }
        } else {
            out.push(index..index + 1);
            head = Some(frozen);
        }
    }
    out
}

/// The edit that unfreezes every frozen run a frame of `targets` falls in: the keyframes it
/// replaced go back where the run starts, and what comes after the run moves by as many frames
/// as the run has grown or shrunk since, so it keeps its place after them. One batch.
pub fn unfreeze(
    document: &Document,
    scene: SceneId,
    targets: &[FreezeTarget],
) -> Result<Vec<Command>, FreezeError> {
    let layers = scene_timeline(document, scene)
        .ok_or(FreezeError::NoSuchLayer)?
        .layers();
    let mut commands = Vec::new();
    let mut done = Vec::new();
    // How many fewer times each picture is shown once the runs are unfrozen.
    let mut dropped: HashMap<BitmapId, isize> = HashMap::new();
    for target in targets {
        if done.contains(&target.layer) {
            continue;
        }
        done.push(target.layer);
        let layer = layers
            .iter()
            .find(|l| l.id() == target.layer)
            .ok_or(FreezeError::NoSuchLayer)?;
        let picked: Vec<(u32, u32)> = targets
            .iter()
            .filter(|t| t.layer == target.layer)
            .map(|t| (t.first.min(t.last), t.first.max(t.last)))
            .collect();
        let spans = layer.spans();
        let chosen: Vec<std::ops::Range<usize>> = runs(spans)
            .into_iter()
            .filter(|run| {
                let from = spans[run.start].start();
                let to = spans[run.end - 1].end();
                picked.iter().any(|&(a, b)| u64::from(a) < to && b >= from)
            })
            .collect();
        let Some(first) = chosen.first() else {
            continue;
        };
        if layer.is_locked() {
            return Err(FreezeError::Locked(layer.name().to_owned()));
        }
        // Every keyframe from the first run on is taken out and put back where it now goes.
        let mut rebuilt: Vec<FrameSpan> = Vec::new();
        let mut shift: i64 = 0;
        let mut runs = chosen.iter().peekable();
        let mut index = first.start;
        while index < spans.len() {
            if let Some(run) = runs.next_if(|r| r.start == index) {
                let start = spans[run.start].start();
                let frozen_frames = spans[run.end - 1].end() - u64::from(start);
                let kept = spans[run.start]
                    .frozen()
                    .map(Frozen::original)
                    .unwrap_or_default();
                let at = moved(start, shift)?;
                if let Some(original_start) = kept.first().map(FrameSpan::start) {
                    for span in &spans[run.clone()] {
                        count_pictures(span, 1, &mut dropped);
                    }
                    for span in kept {
                        count_pictures(span, -1, &mut dropped);
                    }
                    for span in kept {
                        let to = moved(span.start(), i64::from(at) - i64::from(original_start))?;
                        rebuilt.push(span.retimed(to, span.duration()));
                    }
                    let grown = spans[run.start].frozen().map_or(0, Frozen::original_frames);
                    shift += grown as i64 - frozen_frames as i64;
                } else {
                    // Nothing to put back: the keyframes stay, no longer marked frozen.
                    for span in &spans[run.clone()] {
                        let to = moved(span.start(), shift)?;
                        rebuilt.push(span.retimed(to, span.duration()).with_frozen(None));
                    }
                }
                index = run.end;
            } else {
                let span = &spans[index];
                rebuilt.push(span.retimed(moved(span.start(), shift)?, span.duration()));
                index += 1;
            }
        }
        for span in &spans[first.start..] {
            commands.push(Command::RemoveSpan {
                scene,
                layer: layer.id(),
                start: span.start(),
            });
        }
        commands.extend(rebuilt.into_iter().map(|span| Command::InsertSpan {
            scene,
            layer: layer.id(),
            span,
        }));
    }
    if commands.is_empty() {
        return Err(FreezeError::NothingToUnfreeze);
    }
    // The frozen pictures nothing else shows leave the library with their keyframes.
    let mut gone: Vec<BitmapId> = dropped
        .into_iter()
        .filter(|&(id, fewer)| fewer > 0 && uses(document, id) == fewer.unsigned_abs())
        .map(|(id, _)| id)
        .collect();
    gone.sort_unstable_by(|a, b| a.as_uuid().cmp(b.as_uuid()));
    commands.extend(gone.into_iter().map(Command::RemoveBitmap));
    Ok(commands)
}

/// Adds `by` for each element of `span` that shows a picture, by picture.
fn count_pictures(span: &FrameSpan, by: isize, counts: &mut HashMap<BitmapId, isize>) {
    for content in span.elements() {
        if let Content::Bitmap(placed) = content {
            *counts.entry(placed.bitmap()).or_default() += by;
        }
    }
}

/// `frame` moved by `by` frames, if it stays a frame.
fn moved(frame: u32, by: i64) -> Result<u32, FreezeError> {
    u32::try_from(i64::from(frame) + by)
        .map_err(|_| FreezeError::Invalid("the keyframes would move off the timeline".into()))
}

#[cfg(test)]
#[path = "unfreeze_tests.rs"]
mod tests;
