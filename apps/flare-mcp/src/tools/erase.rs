//! The Eraser: rub out along a path in one of Animate's modes, or Faucet.

use flare_core::{LayerId, ShapeId};
use flare_tools::eraser::{EraseMode, EraseRequest, TipShape, plan};
use glamx::DVec2;
use rmcp::{handler::server::wrapper::Parameters, tool, tool_router};
use serde_json::json;

use crate::ops::{apply, first_scene, parse_id};
use crate::params_erase::Erase;
use crate::server::{FlareServer, Outcome};

#[tool_router(router = erase_tools, vis = "pub(super)")]
impl FlareServer {
    #[tool(
        description = "Eraser: rub out the fills and lines a round or square tip `size` across passes over along `points` (one point is a dot) at `frame`, as one undo step, as a drag with the desktop app's Eraser does. `mode` normal (default) rubs fills and lines; fills spares lines; lines spares fills; selected-fills rubs only the fills of the shapes in `selected`; inside rubs only the fill under the first point. `faucet` true deletes the part of the shape under the first point instead: its line when the point is on the line, else its fill; a one-part shape goes whole. Object Drawing shapes are spared unless listed in `selected`. Symbols, bitmaps and text are left. `layer` keeps it to one layer or folder. Erasing nothing is refused."
    )]
    fn erase(&self, Parameters(args): Parameters<Erase>) -> Outcome {
        self.write(args.expected_revision, |state| {
            let scene = first_scene(state)?;
            let name = args.mode.as_deref().unwrap_or("normal");
            let mode = EraseMode::parse(name).ok_or_else(|| {
                format!("Eraser: no mode '{name}'; normal, fills, lines, selected-fills or inside")
            })?;
            let shape_name = args.shape.as_deref().unwrap_or("round");
            let tip = TipShape::parse(shape_name)
                .ok_or_else(|| format!("Eraser: no shape '{shape_name}'; round or square"))?;
            let layer = args
                .layer
                .as_deref()
                .map(|id| parse_id(id, "layer").map(LayerId::from_uuid))
                .transpose()?;
            let selected = args
                .selected
                .iter()
                .flatten()
                .map(|id| parse_id(id, "selected shape").map(ShapeId::from_uuid))
                .collect::<Result<Vec<_>, _>>()?;
            let frame = args.frame.unwrap_or(0);
            let request = EraseRequest {
                mode,
                tip,
                faucet: args.faucet.unwrap_or(false),
                points: args.points.iter().map(|p| DVec2::from(*p)).collect(),
                size: args.size.unwrap_or(20.0),
                frame,
                layer,
                selected,
            };
            let commands = plan(state.session.document(), scene, &request)
                .map_err(|e| format!("Eraser: {e}"))?;
            let revision = apply(state, commands)?;
            Ok(json!({
                "mode": mode.name(),
                "faucet": request.faucet,
                "frame": frame,
                "erased": true,
                "revision": revision["revision"].clone(),
            }))
        })
    }
}
