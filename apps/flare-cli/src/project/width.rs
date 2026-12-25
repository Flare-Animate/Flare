//! `flare width` on a project file: the stroke an edit names, the change made to its width points
//! (as one batch of `flare_tools::width` commands), and what `show` reports.

use anyhow::{Result, anyhow};
use flare_core::SceneId;
use flare_document::{ProfilePreset, WidthProfile};
use flare_tools::ops::SpanRef;
use flare_tools::width::saved::{SavedProfile, with_saved, without_saved};
use flare_tools::width::{self, PointEdit, WidthToolError};

use crate::saved_widths;
use serde_json::{Value, json};

use super::*;

/// The stroke an edit is made on: the first keyframe's first frame `at`, its layer (or the first
/// layer) and the element in it counted from 0 at the bottom.
pub struct WidthTarget {
    pub path: std::path::PathBuf,
    pub at: u32,
    pub layer: Option<uuid::Uuid>,
    pub element: usize,
}

/// The change a width edit makes.
pub enum WidthAction {
    Preset(ProfilePreset),
    /// A profile the person saved (`flare width profile --saved`).
    Saved(WidthProfile),
    Uniform,
    Add {
        t: f32,
        left: Option<f32>,
        right: Option<f32>,
    },
    Move {
        index: usize,
        t: Option<f32>,
        left: Option<f32>,
        right: Option<f32>,
    },
    Remove {
        index: usize,
    },
}

impl WidthAction {
    fn name(&self) -> &'static str {
        match self {
            Self::Preset(_) | Self::Saved(_) | Self::Uniform => "profile",
            Self::Add { .. } => "add-point",
            Self::Move { .. } => "move-point",
            Self::Remove { .. } => "remove-point",
        }
    }
}

/// Makes `action` on the target stroke, writes the project back and reports what was done.
pub fn width_edit(target: &WidthTarget, action: &WidthAction) -> Result<Value> {
    let mut session = open_session(&target.path)?;
    let (scene, layer) = first_scene_layer(&session, target.layer)?;
    let at = SpanRef {
        layer,
        start: target.at,
        element: target.element,
    };
    let (commands, index) = make_edit(session.document(), scene, at, action)?;
    session.apply(commands)?;
    commit_session(&session, &target.path)?;
    let points = points_of(&session, scene, at);
    Ok(
        json!({ "action": action.name(), "frame": target.at, "changed": true, "index": index, "points": points }),
    )
}

/// The stroke's width points as JSON, read without changing anything.
pub fn width_show(target: &WidthTarget) -> Result<Value> {
    let session = open_session(&target.path)?;
    let (scene, layer) = first_scene_layer(&session, target.layer)?;
    let at = SpanRef {
        layer,
        start: target.at,
        element: target.element,
    };
    let view = width::view(session.document(), scene, at)
        .ok_or_else(|| anyhow!("Width: the element is not a stroked shape"))?;
    let points: Vec<Value> = view
        .profile
        .as_ref()
        .map(|p| {
            p.points()
                .iter()
                .map(|q| json!({ "t": q.t, "left": q.left, "right": q.right }))
                .collect()
        })
        .unwrap_or_default();
    let profile = view
        .profile
        .as_ref()
        .and_then(WidthProfile::preset)
        .map_or_else(
            || {
                if view.profile.is_some() {
                    "custom"
                } else {
                    "uniform"
                }
            },
            |p| p.key(),
        );
    Ok(json!({ "frame": target.at, "profile": profile, "points": points }))
}

fn points_of(session: &flare_history::EditorSession, scene: SceneId, at: SpanRef) -> usize {
    width::view(session.document(), scene, at)
        .and_then(|v| v.profile.map(|p| p.points().len()))
        .unwrap_or(0)
}

fn make_edit(
    document: &flare_document::Document,
    scene: SceneId,
    at: SpanRef,
    action: &WidthAction,
) -> Result<(Vec<flare_commands::Command>, Option<usize>)> {
    let refuse = |e: WidthToolError| anyhow!("Width: {e}");
    match *action {
        WidthAction::Saved(ref profile) => Ok((
            width::set_profile(document, scene, &[at], Some(profile.clone())).map_err(refuse)?,
            None,
        )),
        WidthAction::Preset(preset) => Ok((
            width::set_preset(document, scene, &[at], preset).map_err(refuse)?,
            None,
        )),
        WidthAction::Uniform => Ok((
            width::set_profile(document, scene, &[at], None).map_err(refuse)?,
            None,
        )),
        WidthAction::Add { t, left, right } => {
            // A side not given keeps the width the stroke has at that place.
            let (l, r) = width::view(document, scene, at)
                .and_then(|v| v.profile)
                .map_or((1.0, 1.0), |p| p.at(t));
            let edit = PointEdit::Add {
                t,
                left: left.unwrap_or(l),
                right: right.unwrap_or(r),
            };
            let (commands, index) = width::edit_point(document, scene, at, edit).map_err(refuse)?;
            Ok((commands, index))
        }
        WidthAction::Move {
            index,
            t,
            left,
            right,
        } => {
            let current = width::view(document, scene, at)
                .and_then(|v| v.profile)
                .and_then(|p| p.points().get(index).copied())
                .ok_or_else(|| anyhow!("Width: there is no width point {index} on this stroke"))?;
            let edit = PointEdit::Set {
                index,
                t: t.unwrap_or(current.t),
                left: left.unwrap_or(current.left),
                right: right.unwrap_or(current.right),
            };
            let (commands, index) = width::edit_point(document, scene, at, edit).map_err(refuse)?;
            Ok((commands, index))
        }
        WidthAction::Remove { index } => {
            let (commands, _) = width::edit_point(document, scene, at, PointEdit::Remove { index })
                .map_err(refuse)?;
            Ok((commands, None))
        }
    }
}

/// Keeps the profile of the stroke at `target` under `name`, in the settings file. The document
/// is not changed.
pub fn save_profile(target: &WidthTarget, name: &str) -> Result<Value> {
    let session = open_session(&target.path)?;
    let (scene, layer) = first_scene_layer(&session, target.layer)?;
    let at = SpanRef {
        layer,
        start: target.at,
        element: target.element,
    };
    let profile = width::view(session.document(), scene, at)
        .ok_or_else(|| anyhow!("Width: the element is not a stroked shape"))?
        .profile
        .ok_or_else(|| {
            anyhow!("Width: the stroke has no width profile to save: give it one first")
        })?;
    let entry = SavedProfile::new(name, &profile).map_err(|e| anyhow!("Width: {e}"))?;
    let list = with_saved(&saved_widths::load()?, entry).map_err(|e| anyhow!("Width: {e}"))?;
    let points = profile.points().len();
    saved_widths::store(&list)?;
    Ok(json!({ "saved": name.trim(), "points": points, "saved_profiles": list.len() }))
}

/// Takes the saved profile called `name` out of the settings file.
pub fn forget_profile(name: &str) -> Result<Value> {
    let list = saved_widths::load()?;
    if flare_tools::width::saved::find(&list, name).is_none() {
        return Err(anyhow!("Width: no saved profile named '{}'", name.trim()));
    }
    let kept = without_saved(&list, name);
    saved_widths::store(&kept)?;
    Ok(json!({ "forgotten": name.trim(), "saved_profiles": kept.len() }))
}

/// The saved profiles, by name and point count, read from the settings file.
pub fn saved_profiles() -> Result<Value> {
    let list = saved_widths::load()?;
    let names: Vec<Value> = list
        .iter()
        .map(|p| json!({ "name": p.name, "points": p.points.len() }))
        .collect();
    Ok(json!({ "saved_profiles": names }))
}
