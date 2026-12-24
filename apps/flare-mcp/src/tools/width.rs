//! A stroke's width for an agent: a built-in profile, or width points added, moved and removed, as
//! one undo step each (`flare_tools::width`, as `flare width` and the desktop tool call).

use flare_document::{ProfilePreset, WidthProfile};
use flare_tools::ops::SpanRef;
use flare_tools::width::{self, PointEdit, WidthToolError};
use rmcp::{handler::server::wrapper::Parameters, tool, tool_router};
use serde_json::{Value, json};

use crate::ops::{apply, first_scene, target_layer};
use crate::params_width::{AddPoint, MovePoint, RemovePoint, SetProfile, WidthTarget};
use crate::server::{FlareServer, Outcome, State};

#[tool_router(router = width_tools, vis = "pub(super)")]
impl FlareServer {
    #[tool(
        description = "Width tool: give a stroke a built-in width profile (\"taper_both\", \"taper_start\", \"taper_end\", \"bulge\", \"pinch\"), or \"uniform\" to make it one width all along, as one undo step. The stroke is a stroked shape on a keyframe. Refused for a shape with no stroke, or an unknown profile."
    )]
    fn width_set_profile(&self, Parameters(a): Parameters<SetProfile>) -> Outcome {
        let preset = if a.preset.eq_ignore_ascii_case("uniform") {
            None
        } else {
            Some(
                ProfilePreset::from_key(&a.preset)
                    .ok_or_else(|| format!("Width: no profile named '{}'", a.preset))?,
            )
        };
        self.write(a.target.expected_revision, |state| {
            edit(state, &a.target, |doc, scene, at| match preset {
                Some(preset) => width::set_preset(doc, scene, &[at], preset),
                None => width::set_profile(doc, scene, &[at], None),
            })
        })
    }

    #[tool(
        description = "Width tool: add a width point to a stroke at `t` (0 at its start, 1 at its end, by length), or replace the one there, as one undo step. `left` and `right` are factors of the stroke's width (1 is the width set in Properties); left out, the stroke's width at that place is kept. Refused past 64 points or out of range."
    )]
    fn width_add_point(&self, Parameters(a): Parameters<AddPoint>) -> Outcome {
        self.write(a.target.expected_revision, |state| {
            let (t, left, right) = (a.t, a.left, a.right);
            let at = stroke_at(state, &a.target)?;
            let (l, r) = width::view(state.session.document(), at.0, at.1).and_then(|v| v.profile).map_or((1.0, 1.0), |p| p.at(t));
            let edit = PointEdit::Add { t, left: left.unwrap_or(l), right: right.unwrap_or(r) };
            let (commands, index) = width::edit_point(state.session.document(), at.0, at.1, edit).map_err(|e| format!("Width: {e}"))?;
            let revision = apply(state, commands)?;
            Ok(json!({ "revision": revision["revision"].clone(), "frame": a.target.at, "index": index }))
        })
    }

    #[tool(
        description = "Width tool: move width point N of a stroke along it and set its widths, as one undo step. Values left out stay as they are. Refused when there is no such point."
    )]
    fn width_move_point(&self, Parameters(a): Parameters<MovePoint>) -> Outcome {
        self.write(a.target.expected_revision, |state| {
            let at = stroke_at(state, &a.target)?;
            let current = width::view(state.session.document(), at.0, at.1)
                .and_then(|v| v.profile)
                .and_then(|p| p.points().get(a.index).copied())
                .ok_or_else(|| format!("Width: there is no width point {} on this stroke", a.index))?;
            let edit = PointEdit::Set {
                index: a.index,
                t: a.t.unwrap_or(current.t),
                left: a.left.unwrap_or(current.left),
                right: a.right.unwrap_or(current.right),
            };
            let (commands, index) = width::edit_point(state.session.document(), at.0, at.1, edit).map_err(|e| format!("Width: {e}"))?;
            let revision = apply(state, commands)?;
            Ok(json!({ "revision": revision["revision"].clone(), "frame": a.target.at, "index": index }))
        })
    }

    #[tool(
        description = "Width tool: take width point N away from a stroke, as one undo step. A stroke left with no points is one width all along again. Refused when there is no such point."
    )]
    fn width_remove_point(&self, Parameters(a): Parameters<RemovePoint>) -> Outcome {
        self.write(a.target.expected_revision, |state| {
            let at = stroke_at(state, &a.target)?;
            let (commands, _) = width::edit_point(
                state.session.document(),
                at.0,
                at.1,
                PointEdit::Remove { index: a.index },
            )
            .map_err(|e| format!("Width: {e}"))?;
            let revision = apply(state, commands)?;
            Ok(json!({ "revision": revision["revision"].clone(), "frame": a.target.at }))
        })
    }

    #[tool(
        description = "Width tool, read only: a stroke's profile name (or \"custom\" or \"uniform\") and its width points, each with its position and left and right factors. Changes nothing."
    )]
    fn width_show(&self, Parameters(a): Parameters<WidthTarget>) -> Outcome {
        self.read(|state| {
            let (scene, at) = stroke_at(state, &a)?;
            let view = width::view(state.session.document(), scene, at)
                .ok_or_else(|| "Width: the element is not a stroked shape".to_owned())?;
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
            Ok(json!({ "frame": a.at, "profile": profile, "points": points }))
        })
    }
}

/// The scene and the stroke a width tool names.
fn stroke_at(
    state: &State,
    target: &WidthTarget,
) -> Result<(flare_core::SceneId, SpanRef), String> {
    let scene = first_scene(state)?;
    let layer = target_layer(state, target.layer.as_deref())?;
    Ok((
        scene,
        SpanRef {
            layer,
            start: target.at,
            element: target.element,
        },
    ))
}

/// Makes the edit `make` names on the stroke `target` names and reports the new revision.
fn edit(
    state: &mut State,
    target: &WidthTarget,
    make: impl FnOnce(
        &flare_document::Document,
        flare_core::SceneId,
        SpanRef,
    ) -> Result<Vec<flare_commands::Command>, WidthToolError>,
) -> Result<Value, String> {
    let (scene, at) = stroke_at(state, target)?;
    let commands = make(state.session.document(), scene, at).map_err(|e| format!("Width: {e}"))?;
    let revision = apply(state, commands)?;
    Ok(json!({ "revision": revision["revision"].clone(), "frame": target.at }))
}
