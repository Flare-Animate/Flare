//! Move Corner: move an end or corner of merged drawing, with the lines joined there, as a drag
//! on it with the desktop app's Selection tool.

use flare_core::LayerId;
use flare_tools::reshape::{self, CornerGrab, DEFAULT_TOLERANCE};
use glamx::DVec2;
use rmcp::{handler::server::wrapper::Parameters, tool, tool_router};
use serde_json::{Value, json};

use crate::ops::{apply, first_scene, parse_id};
use crate::params_move_corner::MoveCorner;
use crate::server::{FlareServer, Outcome, State};

#[tool_router(router = move_corner_tools, vis = "pub(super)")]
impl FlareServer {
    #[tool(
        description = "Move Corner: move the end of a drawn line, or a corner where an outline turns, as the desktop app's Selection tool does with merged drawing, as one undo step. Takes hold of the end or corner of merged drawing nearest `from` within `tolerance` and moves it to `to`; every merged line in the same keyframe that meets it there moves too, so lines drawn end to end (a stick figure's limbs) stay joined. A point a line runs smoothly through is not a corner: bend_edge bends there. Drawing objects are not reshaped this way. `layer` keeps it to one layer; otherwise every unlocked layer at `frame`. No corner near `from` is refused. `dry_run` only says which corner would be taken and what is joined to it, and needs no write access."
    )]
    fn move_corner(&self, Parameters(args): Parameters<MoveCorner>) -> Outcome {
        if args.dry_run.unwrap_or(false) {
            return self.read(|state| {
                let scene = first_scene(state)?;
                let tolerance =
                    reshape::clamp_tolerance(args.tolerance.unwrap_or(DEFAULT_TOLERANCE));
                let layer = layer_of(&args)?;
                let from = DVec2::from(args.from);
                let grab = reshape::corner_at(
                    state.session.document(),
                    scene,
                    args.frame.unwrap_or(0),
                    layer,
                    from,
                    tolerance,
                )
                .ok_or_else(|| {
                    format!(
                        "Move corner: no merged line or shape has an end or corner within {tolerance} of ({}, {})",
                        from.x, from.y
                    )
                })?;
                Ok(report(&grab, false))
            });
        }
        self.write(args.expected_revision, |state| {
            let (grab, commands) = take(state, &args)?;
            let revision = apply(state, commands)?;
            let mut out = report(&grab, true);
            out["revision"] = revision["revision"].clone();
            Ok(out)
        })
    }
}

fn layer_of(args: &MoveCorner) -> Result<Option<LayerId>, String> {
    args.layer
        .as_deref()
        .map(|id| parse_id(id, "layer").map(LayerId::from_uuid))
        .transpose()
}

/// The corner `args` takes hold of and the commands that move it.
fn take(
    state: &State,
    args: &MoveCorner,
) -> Result<(CornerGrab, Vec<flare_commands::Command>), String> {
    let scene = first_scene(state)?;
    reshape::move_corner_near(
        state.session.document(),
        scene,
        args.frame.unwrap_or(0),
        layer_of(args)?,
        DVec2::from(args.from),
        DVec2::from(args.to),
        args.tolerance.unwrap_or(DEFAULT_TOLERANCE),
    )
    .map_err(|e| format!("Move corner: {e}"))
}

fn report(grab: &CornerGrab, moved: bool) -> Value {
    let joined: Vec<Value> = grab
        .joined
        .iter()
        .map(|(element, segment)| json!({ "element": element, "segment": segment }))
        .collect();
    json!({
        "corner": {
            "layer": grab.at.layer.as_uuid(),
            "start": grab.at.start,
            "point": [grab.point.x, grab.point.y],
            "joined": joined,
        },
        "moved": moved,
    })
}
