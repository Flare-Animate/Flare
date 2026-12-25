//! Expand Fill, Soften Fill Edges and Convert Lines to Fills for an agent: the shapes of one
//! keyframe change as one undo step (`flare_tools::grow`, as the Modify > Shape menu and
//! `flare grow` call).

use flare_tools::grow::{Grow, grow_selection};
use flare_tools::ops::SpanRef;
use rmcp::{handler::server::wrapper::Parameters, tool, tool_router};
use serde_json::json;

use crate::ops::{apply, first_scene, target_layer};
use crate::params_grow::GrowShapes;
use crate::server::{FlareServer, Outcome};

#[tool_router(router = grow_tools, vis = "pub(super)")]
impl FlareServer {
    #[tool(
        description = "Shape commands: `op` expand grows each selected fill by `distance` (4 by default; `inset` shrinks it instead), soften gives its edge `steps` bands (4 by default) `distance` wide (8 by default), and lines turns each line into a filled outline of its width in the line's colour. Each change is one undo step."
    )]
    fn grow_shapes(&self, Parameters(a): Parameters<GrowShapes>) -> Outcome {
        let op = match a.op.as_str() {
            "expand" => Grow::Expand {
                distance: a.distance.unwrap_or(4.0),
                inset: a.inset.unwrap_or(false),
            },
            "soften" => Grow::Soften {
                distance: a.distance.unwrap_or(8.0),
                steps: a.steps.unwrap_or(4),
                inset: a.inset.unwrap_or(false),
            },
            "lines" => Grow::LinesToFills,
            other => return Err(format!("op is expand, soften or lines, not {other:?}")),
        };
        self.write(a.expected_revision, |state| {
            let scene = first_scene(state)?;
            let layer = target_layer(state, a.layer.as_deref())?;
            let targets: Vec<SpanRef> = a
                .elements
                .iter()
                .map(|&element| SpanRef {
                    layer,
                    start: a.at,
                    element,
                })
                .collect();
            let commands = grow_selection(state.session.document(), scene, &targets, op)
                .map_err(|e| format!("Shape: {e}"))?;
            let revision = apply(state, commands)?;
            Ok(json!({ "revision": revision["revision"].clone(), "op": op.key() }))
        })
    }
}
