//! Shape hints for an agent: the points that steer a shape tween's morph, added, moved, removed and
//! read, as one undo step each (`flare_tools::hints`, as the desktop app and `flare hint` call).

use flare_document::{MAX_SHAPE_HINTS, hint_index};
use flare_tools::hints::{self, HintSide, HintToolError, HintsView};
use glamx::DVec2;
use rmcp::{handler::server::wrapper::Parameters, tool, tool_router};
use serde_json::{Value, json};

use crate::ops::{apply, first_scene, target_layer};
use crate::params_hints::{HintLetter, HintMove, HintTarget};
use crate::server::{FlareServer, Outcome, State};

#[tool_router(router = hint_tools, vis = "pub(super)")]
impl FlareServer {
    #[tool(
        description = "Shape hints: add a hint to the shape tween at `at` (a frame of the tween, or the keyframe it ends on). It sits at the centre of both shapes, unplaced until it is moved onto an edge. Refused with no shape tween there or past the letter z. One undo step (needs write access)."
    )]
    fn hint_add(&self, Parameters(a): Parameters<HintTarget>) -> Outcome {
        self.write(a.expected_revision, |state| {
            let (scene, layer) = hint_scope(state, &a)?;
            let commands =
                hints::add(state.session.document(), scene, layer, a.at).map_err(refuse)?;
            let revision = apply(state, commands)?;
            Ok(json!({ "revision": revision["revision"].clone(), "frame": a.at }))
        })
    }

    #[tool(
        description = "Shape hints: move one end of hint `letter` to (x, y), snapped to the nearest point on that keyframe's outline, so a hint lands placed when it is dropped on an edge. `side` is \"start\" or \"end\". One undo step (needs write access)."
    )]
    fn hint_move(&self, Parameters(a): Parameters<HintMove>) -> Outcome {
        self.write(a.target.expected_revision, |state| {
            let (scene, layer) = hint_scope(state, &a.target)?;
            let index = letter_index(&a.letter)?;
            let side = match a.side.as_str() {
                "start" => HintSide::Start,
                "end" => HintSide::End,
                other => {
                    return Err(format!(
                        "Hints: side must be \"start\" or \"end\", not \"{other}\""
                    ));
                }
            };
            let to = DVec2::new(a.x, a.y);
            let commands = hints::move_hint(
                state.session.document(),
                scene,
                layer,
                a.target.at,
                index,
                side,
                to,
            )
            .map_err(refuse)?;
            let revision = apply(state, commands)?;
            Ok(json!({ "revision": revision["revision"].clone(), "frame": a.target.at }))
        })
    }

    #[tool(
        description = "Shape hints: remove hint `letter`; the later letters move down one. One undo step (needs write access)."
    )]
    fn hint_remove(&self, Parameters(a): Parameters<HintLetter>) -> Outcome {
        self.write(a.target.expected_revision, |state| {
            let (scene, layer) = hint_scope(state, &a.target)?;
            let index = letter_index(&a.letter)?;
            let commands =
                hints::remove(state.session.document(), scene, layer, a.target.at, index)
                    .map_err(refuse)?;
            let revision = apply(state, commands)?;
            Ok(json!({ "revision": revision["revision"].clone(), "frame": a.target.at }))
        })
    }

    #[tool(
        description = "Shape hints: take every hint of the shape tween away, as one undo step (needs write access)."
    )]
    fn hint_clear(&self, Parameters(a): Parameters<HintTarget>) -> Outcome {
        self.write(a.expected_revision, |state| {
            let (scene, layer) = hint_scope(state, &a)?;
            let commands =
                hints::clear(state.session.document(), scene, layer, a.at).map_err(refuse)?;
            let revision = apply(state, commands)?;
            Ok(json!({ "revision": revision["revision"].clone(), "frame": a.at }))
        })
    }

    #[tool(
        description = "Shape hints, read only: the shape tween at `at`, which side the frame is on, and each hint's letter, its start and end points, and whether each lies on its keyframe's outline (placed). Only placed hints steer the morph. Changes nothing."
    )]
    fn hint_show(&self, Parameters(a): Parameters<HintTarget>) -> Outcome {
        self.read(|state| {
            let (scene, layer) = hint_scope(state, &a)?;
            let view = hints::view(state.session.document(), scene, layer, a.at)
                .ok_or_else(|| "Hints: no shape tween at this frame".to_owned())?;
            Ok(view_json(&view))
        })
    }
}

fn refuse(e: HintToolError) -> String {
    format!("Hints: {e}")
}

fn letter_index(letter: &str) -> Result<usize, String> {
    hint_index(letter)
        .filter(|&i| i < MAX_SHAPE_HINTS)
        .ok_or_else(|| format!("Hints: there is no hint letter '{letter}' (a to z)"))
}

fn hint_scope(
    state: &State,
    target: &HintTarget,
) -> Result<(flare_core::SceneId, flare_core::LayerId), String> {
    let scene = first_scene(state)?;
    let layer = target_layer(state, target.layer.as_deref())?;
    Ok((scene, layer))
}

/// A shape tween's hints as JSON: points as `[x, y]`, placement as booleans.
fn view_json(view: &HintsView) -> Value {
    let side = match view.tween.side {
        HintSide::Start => "start",
        HintSide::End => "end",
    };
    let hints: Vec<Value> = view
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
    json!({ "tween_start": view.tween.start, "side": side, "hints": hints })
}
