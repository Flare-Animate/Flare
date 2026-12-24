//! `flare hint` on a project file: the shape tween an edit names, the change made to its hints (as
//! one batch of `flare_tools::hints` commands), and what `show` reports.

use anyhow::{Result, anyhow};
use flare_document::{MAX_SHAPE_HINTS, hint_index};
use flare_tools::hints::{self, HintSide, HintTween};
use glamx::DVec2;
use serde_json::{Value, json};

use super::*;

/// The shape tween an edit is on: a frame of it (or the keyframe it ends on) and its layer (or the
/// first layer).
pub struct HintTarget {
    pub path: std::path::PathBuf,
    pub at: u32,
    pub layer: Option<uuid::Uuid>,
}

/// The change a hint edit makes.
pub enum HintAction {
    Add,
    Move {
        letter: String,
        side: HintSide,
        x: f64,
        y: f64,
    },
    Remove {
        letter: String,
    },
    Clear,
}

impl HintAction {
    fn name(&self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Move { .. } => "move",
            Self::Remove { .. } => "remove",
            Self::Clear => "clear",
        }
    }
}

/// The index of the hint a letter names, or a refusal.
fn letter_index(letter: &str) -> Result<usize> {
    hint_index(letter)
        .filter(|&i| i < MAX_SHAPE_HINTS)
        .ok_or_else(|| anyhow!("Hint: there is no hint letter '{letter}' (a to z)"))
}

/// Makes `action` on the shape tween at the target, writes the project back and reports it.
pub fn hint_edit(target: &HintTarget, action: &HintAction) -> Result<Value> {
    let mut session = open_session(&target.path)?;
    let (scene, layer) = first_scene_layer(&session, target.layer)?;
    let refuse = |e: hints::HintToolError| anyhow!("Hint: {e}");
    let commands = match action {
        HintAction::Add => hints::add(session.document(), scene, layer, target.at),
        HintAction::Move { letter, side, x, y } => hints::move_hint(
            session.document(),
            scene,
            layer,
            target.at,
            letter_index(letter)?,
            *side,
            DVec2::new(*x, *y),
        ),
        HintAction::Remove { letter } => hints::remove(
            session.document(),
            scene,
            layer,
            target.at,
            letter_index(letter)?,
        ),
        HintAction::Clear => hints::clear(session.document(), scene, layer, target.at),
    }
    .map_err(refuse)?;
    session.apply(commands)?;
    commit_session(&session, &target.path)?;
    let count =
        hints::view(session.document(), scene, layer, target.at).map_or(0, |v| v.hints.len());
    Ok(json!({ "action": action.name(), "frame": target.at, "changed": true, "hints": count }))
}

/// The shape tween's hints as JSON, read without changing anything.
pub fn hint_show(target: &HintTarget) -> Result<Value> {
    let session = open_session(&target.path)?;
    let (scene, layer) = first_scene_layer(&session, target.layer)?;
    let view = hints::view(session.document(), scene, layer, target.at)
        .ok_or_else(|| anyhow!("Hint: no shape tween at frame {}", target.at))?;
    let side = match view.tween {
        HintTween {
            side: HintSide::Start,
            ..
        } => "start",
        HintTween {
            side: HintSide::End,
            ..
        } => "end",
    };
    let rows: Vec<Value> = view
        .hints
        .iter()
        .map(|h| {
            json!({
                "letter": h.letter.to_string(),
                "start": [h.start.x, h.start.y],
                "end": [h.end.x, h.end.y],
                "start_placed": h.start_placed,
                "end_placed": h.end_placed,
            })
        })
        .collect();
    Ok(json!({ "tween_start": view.tween.start, "side": side, "hints": rows }))
}
