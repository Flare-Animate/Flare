//! Deformers for an agent: a grid or a bend line that bends vector artwork, on a symbol instance
//! or on a keyframe, posed point by point and tweened between keyframes
//! (`flare_tools::deformer`, as `flare deform` and the Deform tool use).

use flare_tools::deformer::{self, Direction, Target};
use flare_tools::ops::SpanRef;
use glamx::DVec2;
use rmcp::{handler::server::wrapper::Parameters, tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

use crate::ops::{apply, first_scene, target_layer};
use crate::server::{FlareServer, Outcome, State};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct Deform {
    /// Frame the keyframe starts at.
    pub at: u32,
    /// Layer id; the first layer when left out.
    pub layer: Option<String>,
    /// Which of the keyframe's elements is the instance, counted from 0 at the bottom.
    #[serde(default)]
    pub element: usize,
    /// "instance" (the default: the symbol instance's own, which follows it) or "keyframe"
    /// (everything the keyframe holds, together, in the layer's space).
    pub on: Option<String>,
    /// "grid" (a new grid at rest over the artwork), "bend" (a new straight bend line through
    /// it), "move" (move one point) or "remove".
    pub action: String,
    /// grid: columns and rows, 2 to 16 each; 4 when left out.
    pub columns: Option<usize>,
    pub rows: Option<usize>,
    /// bend: how many points, 2 to 32; 4 when left out.
    pub points: Option<usize>,
    /// bend: "auto" (along the longer side, the default), "horizontal" or "vertical".
    pub direction: Option<String>,
    /// move: which point, a grid's counted row by row from the top left, a bend line's from
    /// its start.
    pub point: Option<usize>,
    /// move: where to, as [x, y] in the space the deformer works in.
    pub to: Option<[f64; 2]>,
    /// Fail unless the project is at this revision (from get_info).
    pub expected_revision: Option<u64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GetDeformer {
    /// Frame the keyframe starts at.
    pub at: u32,
    pub layer: Option<String>,
    #[serde(default)]
    pub element: usize,
    /// "instance" (the default) or "keyframe".
    pub on: Option<String>,
}

fn target(
    state: &State,
    at: u32,
    layer: Option<&str>,
    element: usize,
    on: Option<&str>,
) -> Result<Target, String> {
    let at = SpanRef {
        layer: target_layer(state, layer)?,
        start: at,
        element,
    };
    match on.unwrap_or("instance") {
        "instance" => Ok(Target::Instance(at)),
        "keyframe" => Ok(Target::Keyframe(at)),
        other => Err(format!("`on` takes instance or keyframe, not {other:?}")),
    }
}

#[tool_router(router = deform_tools, vis = "pub(super)")]
impl FlareServer {
    #[tool(
        description = "Deformer: bend vector artwork with a grid (squash and stretch, bulges, warps) or a bend line (a rubber hose arm), on the symbol instance whose keyframe starts at `at` or on that keyframe itself (a character of several parts bends together). Actions: grid, bend, move (one point to [x, y]) or remove; each is one undo step. The artwork stays vector; a motion or shape tween goes from one keyframe's pose to the next point by point (needs write access)."
    )]
    fn deform(&self, Parameters(a): Parameters<Deform>) -> Outcome {
        self.write(a.expected_revision, |state| {
            let scene = first_scene(state)?;
            let target = target(state, a.at, a.layer.as_deref(), a.element, a.on.as_deref())?;
            let document = state.session.document();
            let commands = match a.action.as_str() {
                "grid" => {
                    let grid = deformer::new_grid(
                        document,
                        scene,
                        target,
                        a.columns.unwrap_or(4),
                        a.rows.unwrap_or(4),
                    );
                    grid.and_then(|grid| {
                        deformer::set_deformer(document, scene, target, Some(grid))
                    })
                }
                "bend" => Direction::from_name(a.direction.as_deref().unwrap_or("auto"))
                    .and_then(|direction| {
                        deformer::new_bend(
                            document,
                            scene,
                            target,
                            a.points.unwrap_or(4),
                            direction,
                        )
                    })
                    .and_then(|bend| deformer::set_deformer(document, scene, target, Some(bend))),
                "move" => {
                    let (Some(point), Some([x, y])) = (a.point, a.to) else {
                        return Err("move needs `point` and `to`".to_owned());
                    };
                    deformer::move_point(document, scene, target, point, DVec2::new(x, y))
                }
                "remove" => deformer::set_deformer(document, scene, target, None),
                other => {
                    return Err(format!(
                        "`action` is grid, bend, move or remove, not {other:?}"
                    ));
                }
            }
            .map_err(|e| e.to_string())?;
            let mut out = match commands {
                Some(commands) => apply(state, commands)?,
                None => json!({ "revision": state.session.revision(), "unchanged": true }),
            };
            let now = deformer::deformer_at(state.session.document(), scene, target)
                .map_err(|e| e.to_string())?;
            out["deformer"] = deformer::describe(now.as_ref());
            Ok(out)
        })
    }

    #[tool(
        description = "The deformer on the symbol instance whose keyframe starts at `at`, or on that keyframe (`on`: keyframe): its kind (grid or bend), its points at rest and posed; null when there is none."
    )]
    fn get_deformer(&self, Parameters(a): Parameters<GetDeformer>) -> Outcome {
        self.read(|state| {
            let scene = first_scene(state)?;
            let target = target(state, a.at, a.layer.as_deref(), a.element, a.on.as_deref())?;
            let now = deformer::deformer_at(state.session.document(), scene, target)
                .map_err(|e| e.to_string())?;
            Ok(json!({ "frame": a.at, "deformer": deformer::describe(now.as_ref()) }))
        })
    }
}
