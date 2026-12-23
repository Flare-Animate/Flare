//! Asset Warp from the command line: place, drag or remove a pin on the element of a keyframe, as
//! the desktop tool does, in one undo step.

use anyhow::{Result, anyhow};
use flare_core::{DocumentPoint, SceneId};
use flare_tools::ops::SpanRef;
use flare_tools::warp;
use serde_json::{Value, json};

use super::*;

/// The element a pin edit is made on: the first keyframe's first frame `at`, its layer (or the
/// first layer) and the element in it counted from 0 at the bottom.
pub struct WarpTarget {
    pub path: std::path::PathBuf,
    pub at: u32,
    pub layer: Option<uuid::Uuid>,
    pub element: usize,
}

/// The change a pin edit makes.
pub enum WarpAction {
    Add(DocumentPoint),
    Move { pin: usize, to: DocumentPoint },
    Remove { pin: usize },
}

impl WarpAction {
    fn name(&self) -> &'static str {
        match self {
            Self::Add(_) => "add-pin",
            Self::Move { .. } => "move-pin",
            Self::Remove { .. } => "remove-pin",
        }
    }
}

/// Makes `action` on the target element, writes the project back and reports what was done.
pub fn warp_edit(target: &WarpTarget, action: &WarpAction) -> Result<Value> {
    let mut session = open_session(&target.path)?;
    let (scene, layer) = first_scene_layer(&session, target.layer)?;
    let at = SpanRef {
        layer,
        start: target.at,
        element: target.element,
    };
    let commands = make_edit(session.document(), scene, at, action)?;
    session.apply(commands)?;
    commit_session(&session, &target.path)?;
    Ok(json!({ "action": action.name(), "frame": target.at, "changed": true }))
}

fn make_edit(
    document: &flare_document::Document,
    scene: SceneId,
    at: SpanRef,
    action: &WarpAction,
) -> Result<Vec<flare_commands::Command>> {
    let made = match *action {
        WarpAction::Add(point) => warp::add_pin(document, scene, &[at], point),
        WarpAction::Move { pin, to } => warp::move_pin(document, scene, &[at], pin, to),
        WarpAction::Remove { pin } => warp::remove_pin(document, scene, &[at], pin),
    };
    made.map_err(|e| anyhow!("Asset Warp: {e}"))
}
