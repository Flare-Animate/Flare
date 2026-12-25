//! A stroke's width for an agent: a built-in profile, or width points added, moved and removed, as
//! one undo step each (`flare_tools::width`, as `flare width` and the desktop tool call).

use flare_document::{ProfilePreset, WidthProfile};
use flare_tools::ops::SpanRef;
use flare_tools::width::{self, PointEdit, WidthToolError};
use rmcp::{handler::server::wrapper::Parameters, tool, tool_router};
use serde_json::{Value, json};

use crate::ops::{apply, first_scene, target_layer};
use crate::params_width::{
    AddPoint, ForgetProfile, MovePoint, RemovePoint, SaveProfile, SetProfile, WidthTarget,
};
use crate::server::{FlareServer, Outcome, State};

#[tool_router(router = width_tools, vis = "pub(super)")]
impl FlareServer {
    #[tool(
        description = "Width tool: give a stroke a built-in width profile (\"taper_both\", \"taper_start\", \"taper_end\", \"bulge\", \"pinch\"), or \"uniform\" to make it one width all along, as one undo step. The stroke is a stroked shape on a keyframe. Refused for a shape with no stroke, or an unknown profile."
    )]
    fn width_set_profile(&self, Parameters(a): Parameters<SetProfile>) -> Outcome {
        // The built-in name is checked before any write; a saved name is looked up inside the
        // write, so a missing one changes nothing.
        let preset = match (a.preset.as_deref(), a.saved.as_deref()) {
            (_, Some(_)) => None,
            (Some(name), None) if name.eq_ignore_ascii_case("uniform") => None,
            (Some(name), None) => Some(
                ProfilePreset::from_key(name)
                    .ok_or_else(|| format!("Width: no profile named '{name}'"))?,
            ),
            (None, None) => return Err("Width: give preset or saved".to_owned()),
        };
        self.write(a.target.expected_revision, |state| {
            let profile = match a.saved.as_deref() {
                Some(name) => Some(
                    width::saved::find(
                        &crate::saved_widths::load(state.settings_file.as_deref())?,
                        name,
                    )
                    .and_then(|p| p.profile())
                    .ok_or_else(|| format!("Width: no saved profile named '{}'", name.trim()))?,
                ),
                None => None,
            };
            let saved = a.saved.is_some();
            edit(state, &a.target, |doc, scene, at| {
                if saved {
                    width::set_profile(doc, scene, &[at], profile.clone())
                } else {
                    width::set_preset(doc, scene, &[at], preset.unwrap_or(ProfilePreset::Uniform))
                }
            })
        })
    }

    #[tool(
        description = "Width tool: keep a stroke's width profile under `name` in the settings file (not the project), so width_set_profile can give it to any stroke with `saved`. Refused when the stroke has no profile, the name is empty or over 40 characters, or 32 are kept already. The document is not changed."
    )]
    fn width_save_profile(&self, Parameters(a): Parameters<SaveProfile>) -> Outcome {
        let state = self.lock();
        let (scene, at) = stroke_at(&state, &a.target)?;
        let profile = width::view(state.session.document(), scene, at)
            .and_then(|v| v.profile)
            .ok_or_else(|| {
                "Width: the stroke has no width profile to save: give it one first".to_owned()
            })?;
        let entry = width::saved::SavedProfile::new(&a.name, &profile)
            .map_err(|e| format!("Width: {e}"))?;
        let list = width::saved::with_saved(
            &crate::saved_widths::load(state.settings_file.as_deref())?,
            entry.clone(),
        )
        .map_err(|e| format!("Width: {e}"))?;
        crate::saved_widths::store(state.settings_file.as_deref(), &list)?;
        Ok(json!({ "saved": entry.name, "points": profile.points().len(), "saved_profiles": list.len() }).to_string())
    }

    #[tool(
        description = "Width tool: the saved profiles, by name and point count, read from the settings file. Changes nothing."
    )]
    fn width_saved_profiles(&self) -> Outcome {
        let state = self.lock();
        let list = crate::saved_widths::load(state.settings_file.as_deref())?;
        let names: Vec<Value> = list
            .iter()
            .map(|p| json!({ "name": p.name, "points": p.points.len() }))
            .collect();
        Ok(json!({ "saved_profiles": names }).to_string())
    }

    #[tool(
        description = "Width tool: take a saved profile out of the settings file. Refused when there is no profile of that name."
    )]
    fn width_forget_profile(&self, Parameters(a): Parameters<ForgetProfile>) -> Outcome {
        let state = self.lock();
        let list = crate::saved_widths::load(state.settings_file.as_deref())?;
        if width::saved::find(&list, &a.name).is_none() {
            return Err(format!("Width: no saved profile named '{}'", a.name.trim()));
        }
        let kept = width::saved::without_saved(&list, &a.name);
        crate::saved_widths::store(state.settings_file.as_deref(), &kept)?;
        Ok(json!({ "forgotten": a.name.trim(), "saved_profiles": kept.len() }).to_string())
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
