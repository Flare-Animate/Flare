//! Trimming a clip's start, as a video editor's in point: the keyframe starts at another frame
//! and still ends where it did, and a symbol it shows (a video) starts that many frames further
//! in, so the pictures stay on the frames they were on. Dragged left, the clip shows earlier
//! pictures again, down to the symbol's first.

use flare_commands::Command;
use flare_core::SceneId;
use flare_document::{Content, Layer, Playback};

use crate::frames::{collides, retime};

/// The commands that make the keyframe of `layer` starting at `start` start at `to` instead,
/// keeping its end. `None` when there is no such keyframe, nothing changes, `to` is at or past
/// its end, the earlier frames hold another keyframe, or a symbol it shows has no earlier
/// frame to start from.
pub fn trim_start(scene: SceneId, layer: &Layer, start: u32, to: u32) -> Option<Vec<Command>> {
    let old = layer.spans().iter().find(|s| s.start() == start)?;
    let end = old.end();
    if to == start || u64::from(to) >= end || layer.is_locked() {
        return None;
    }
    if to < start && collides(layer, start, to, u64::from(start)) {
        return None;
    }
    let length = u32::try_from(end - u64::from(to)).ok()?;
    let delta = i64::from(to) - i64::from(start);
    let mut trimmed = retime(old, to, length)?;
    for index in 0..old.element_count() {
        let Some(Content::Instance(instance)) = old.element(index) else {
            continue;
        };
        let playback = instance.playback();
        let first = u32::try_from(i64::from(playback.first_frame) + delta).ok()?;
        let moved = instance.clone().with_playback(Playback {
            first_frame: first,
            ..playback
        });
        trimmed = trimmed.with_element(index, Content::Instance(moved))?;
    }
    Some(vec![
        Command::RemoveSpan {
            scene,
            layer: layer.id(),
            start,
        },
        Command::InsertSpan {
            scene,
            layer: layer.id(),
            span: trimmed,
        },
    ])
}

/// The commands that trim the keyframe of `layer` in `scene` starting at `start`: to start at
/// `to` (its end kept) and, after that, to end just before `end`. Either may be left out; `None`
/// when neither is given, either refuses, or nothing changes.
pub fn trim(
    document: &flare_document::Document,
    scene: SceneId,
    layer: flare_core::LayerId,
    start: u32,
    to: Option<u32>,
    end: Option<u32>,
) -> Option<Vec<Command>> {
    let find = |document: &flare_document::Document| {
        document
            .scenes()
            .iter()
            .find(|s| s.id() == scene)?
            .timeline()
            .layers()
            .iter()
            .find(|l| l.id() == layer)
            .cloned()
    };
    let mut commands = Vec::new();
    let mut first = start;
    let mut now = document.clone();
    if let Some(to) = to.filter(|to| *to != start) {
        commands = trim_start(scene, &find(&now)?, start, to)?;
        now = flare_commands::apply_all(&now, commands.iter().cloned()).ok()??;
        first = to;
    }
    if let Some(end) = end {
        let length = end.checked_sub(first).filter(|l| *l > 0)?;
        let found = find(&now)?;
        let current = found.spans().iter().find(|s| s.start() == first)?;
        if current.duration().get() != length {
            commands.extend(crate::frames::resize_span(scene, &found, first, length)?);
        }
    }
    (!commands.is_empty()).then_some(commands)
}
