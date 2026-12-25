//! The Rectangle and Oval Primitives for an agent: drawn from a box, their options set and read.
//! The shapes and the changes are `flare_tools::primitive`, the same the desktop app, the command
//! line and the handles use; each change is one undo step.

use flare_document::Primitive;
use flare_tools::ops::SpanRef;
use flare_tools::primitive::{self as prim, Change};
use rmcp::{handler::server::wrapper::Parameters, tool, tool_router};
use serde_json::{Value, json};

use super::shapes::{paint, place};
use crate::ops::{apply, first_scene, target_layer};
use crate::params_primitive::{
    DrawOvalPrimitive, DrawRectPrimitive, PrimitiveTarget, SetPrimitive,
};
use crate::server::{FlareServer, Outcome, State};

#[tool_router(router = primitive_tools, vis = "pub(super)")]
impl FlareServer {
    #[tool(
        description = "Rectangle Primitive: draw a rectangle filling the box at `x`, `y`, `width` by `height` whose corner radii stay editable (set them with set_primitive). `radius` rounds every corner, `radii` gives each (top-left, top-right, bottom-right, bottom-left); negative turns a corner inwards, and each radius is held to half the shorter side. Placement, `merge` / `object_drawing`, the fill and outline are as for draw_oval. One undo step (needs write access)."
    )]
    fn draw_rect_primitive(&self, Parameters(args): Parameters<DrawRectPrimitive>) -> Outcome {
        self.write(args.look.expected_revision, |state| {
            let paint = paint(&args.look, true)?;
            let radii = match (args.radius, args.radii) {
                (Some(r), _) => [r; 4],
                (None, Some(list)) => list,
                (None, None) => [0.0; 4],
            };
            let primitive = Primitive::Rect {
                w: args.width,
                h: args.height,
                radii,
            };
            let shape = prim::draw(primitive, args.x, args.y, &paint).map_err(|e| e.to_string())?;
            place(
                state,
                &args.look,
                shape,
                &paint,
                json!({ "shape": "rect_primitive", "primitive": primitive_json(&primitive) }),
            )
        })
    }

    #[tool(
        description = "Oval Primitive: draw the oval filling the box at `x`, `y`, `width` by `height` whose part (`arc_start` to `arc_end` degrees, clockwise from three o'clock), hole (`inner`, a percentage of the radius) and closing (`open` for an open arc, which has no fill and needs a stroke) stay editable with set_primitive. Equal angles, the default, are the whole oval. Placement and the reply are as for draw_oval. One undo step (needs write access)."
    )]
    fn draw_oval_primitive(&self, Parameters(args): Parameters<DrawOvalPrimitive>) -> Outcome {
        self.write(args.look.expected_revision, |state| {
            let open = args.open.unwrap_or(false);
            let paint = paint(&args.look, !open)?;
            let inner = args.inner.unwrap_or(0.0);
            if !(0.0..=99.0).contains(&inner) {
                return Err("inner is between 0 and 99 per cent of the radius".to_owned());
            }
            let primitive = Primitive::Oval {
                w: args.width,
                h: args.height,
                start: args.arc_start.unwrap_or(0.0),
                end: args.arc_end.unwrap_or(0.0),
                inner: inner / 100.0,
                closed: !open,
            };
            let shape = prim::draw(primitive, args.x, args.y, &paint).map_err(|e| e.to_string())?;
            place(
                state,
                &args.look,
                shape,
                &paint,
                json!({ "shape": "oval_primitive", "primitive": primitive_json(&primitive) }),
            )
        })
    }

    #[tool(
        description = "Set a Rectangle or Oval Primitive's options (`w`, `h`; a rectangle's `radius` or `radii`; an oval's `arc_start`, `arc_end`, `inner` (per cent) and `closed`) and draw its outline again, as one undo step. An option the kind does not have is refused. A shape whose outline was reshaped, bent or broken apart is no longer a primitive and is refused by name. Changing nothing is no edit (needs write access)."
    )]
    fn set_primitive(&self, Parameters(a): Parameters<SetPrimitive>) -> Outcome {
        self.write(a.target.expected_revision, |state| {
            let at = primitive_at(state, &a.target)?;
            let inner = match a.inner {
                Some(p) if !(0.0..=99.0).contains(&p) => {
                    return Err("inner is between 0 and 99 per cent of the radius".to_owned());
                }
                Some(p) => Some(p / 100.0),
                None => None,
            };
            let change = Change {
                w: a.w,
                h: a.h,
                radii: match (a.radius, a.radii) {
                    (Some(r), _) => Some([r; 4]),
                    (None, list) => list,
                },
                start: a.arc_start,
                end: a.arc_end,
                inner,
                closed: a.closed,
            };
            let commands = prim::apply(state.session.document(), at.0, at.1, change)
                .map_err(|e| e.to_string())?;
            let changed = !commands.is_empty();
            let mut out = if changed {
                apply(state, commands)?
            } else {
                json!({ "revision": state.session.revision() })
            };
            let (now, _) = prim::primitive_at(state.session.document(), at.0, at.1)
                .ok_or_else(|| "the element is not a Rectangle or Oval Primitive".to_owned())?;
            out["frame"] = json!(a.target.at);
            out["changed"] = json!(changed);
            out["primitive"] = primitive_json(&now);
            Ok(out)
        })
    }

    #[tool(
        description = "Break Apart a Rectangle or Oval Primitive: its outline becomes an ordinary shape in the same place, with no options left to set. One undo step (needs write access). A shape that is not a live primitive is refused by name; a shape already broken apart is refused the same way."
    )]
    fn break_apart_primitive(&self, Parameters(a): Parameters<PrimitiveTarget>) -> Outcome {
        self.write(a.expected_revision, |state| {
            let (scene, at) = primitive_at(state, &a)?;
            let commands = prim::break_apart(state.session.document(), scene, at)
                .ok_or_else(|| "the element is not a Rectangle or Oval Primitive".to_owned())?;
            let mut out = apply(state, commands)?;
            out["frame"] = json!(a.at);
            out["changed"] = json!(true);
            out["primitive"] = Value::Null;
            Ok(out)
        })
    }

    #[tool(
        description = "Read a Rectangle or Oval Primitive's options: its kind, size, corner radii (rect) or angles, hole (`inner`, per cent) and `close` (oval). Changes nothing."
    )]
    fn show_primitive(&self, Parameters(a): Parameters<PrimitiveTarget>) -> Outcome {
        self.read(|state| {
            let (scene, at) = primitive_at(state, &a)?;
            let (now, _) = prim::primitive_at(state.session.document(), scene, at)
                .ok_or_else(|| "the element is not a Rectangle or Oval Primitive".to_owned())?;
            Ok(json!({ "frame": a.at, "primitive": primitive_json(&now) }))
        })
    }
}

/// The scene and the element a primitive tool names.
fn primitive_at(
    state: &State,
    target: &PrimitiveTarget,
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

/// A primitive as the tools report it; an oval's hole in per cent.
fn primitive_json(p: &Primitive) -> Value {
    match *p {
        Primitive::Rect { w, h, radii } => {
            json!({ "kind": "rect", "w": w, "h": h, "radii": radii })
        }
        Primitive::Oval {
            w,
            h,
            start,
            end,
            inner,
            closed,
        } => {
            json!({ "kind": "oval", "w": w, "h": h, "start": start, "end": end, "inner": inner * 100.0, "close": closed })
        }
    }
}
