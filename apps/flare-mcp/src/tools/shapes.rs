//! The Pen, Oval and PolyStar tools through the MCP server: the shapes are
//! `flare_tools::shape_tools`, drawn into a layer of the first scene as `draw_rect` draws.

use flare_core::Rgba8;
use flare_document::{Shape, Stroke, StrokeStyle};
use flare_tools::shape_tools::{self, Paint, PenClick};
use rmcp::{handler::server::wrapper::Parameters, tool, tool_router};
use serde_json::{Value, json};

use crate::color::parse_color;
use crate::ops::{apply, color_or, duration, first_scene, target_layer};
use crate::params_shapes::{DrawOval, DrawPen, DrawPolystar, ShapeLook};
use crate::server::{FlareServer, Outcome, State};

/// The fill and outline `look` describes. An open path (`filled` false) is a line, so with no
/// `stroke` it takes `color` for the line.
pub(super) fn paint(look: &ShapeLook, filled: bool) -> Result<Paint, String> {
    let fill = color_or(look.color.as_deref(), Rgba8::opaque(0, 0, 0))?;
    let outline = look
        .stroke
        .as_deref()
        .or(if filled { None } else { look.color.as_deref() });
    let style = match look.stroke_style.as_deref() {
        None => StrokeStyle::Solid,
        Some(name) => StrokeStyle::parse(name).ok_or_else(|| {
            format!(
                "unknown stroke style {name:?}, expected one of {}",
                StrokeStyle::name_list()
            )
        })?,
    };
    let stroke = match outline {
        Some(color) => {
            let color = parse_color(color)?;
            let width = look.stroke_width.unwrap_or(2.0);
            Some(
                Stroke::new(width, color)
                    .map_err(|e| e.to_string())?
                    .with_style(style),
            )
        }
        None if look.stroke_style.is_some() => {
            return Err("stroke_style needs a stroke color".to_owned());
        }
        // An open pen path with no color at all is a black line.
        None if !filled => Some(
            Stroke::new(look.stroke_width.unwrap_or(2.0), Rgba8::opaque(0, 0, 0))
                .map_err(|e| e.to_string())?,
        ),
        None => None,
    };
    Ok(Paint { fill, stroke })
}

/// Draws `shape` as `draw_rect` draws a rectangle and reports where it went and how it is
/// stroked.
pub(super) fn place(
    state: &mut State,
    look: &ShapeLook,
    shape: Shape,
    paint: &Paint,
    mut report: Value,
) -> Result<Value, String> {
    let scene = first_scene(state)?;
    let shape = look.fill.apply(state.session.document(), shape)?;
    let target = match look.layer.as_deref() {
        Some(text) => flare_tools::ops::Target::Layer(target_layer(state, Some(text))?),
        None => flare_tools::ops::Target::Default,
    };
    let plan = flare_tools::ops::draw_shapes(
        state.session.document(),
        scene,
        target,
        look.start.unwrap_or(state.playhead),
        Some(duration(look.duration)?),
        vec![shape.merged(look.merged())],
        "Layer 1",
    )
    .map_err(|e| format!("cannot draw: {e}"))?;
    let elements: Vec<usize> = plan.placed.iter().map(|at| at.element).collect();
    let mut out = apply(state, plan.commands)?;
    out["layer"] = json!(plan.layer.as_uuid());
    out["element"] = json!(elements.first().copied().unwrap_or(0));
    out["elements"] = json!(elements);
    out["object_drawing"] = json!(!look.merged());
    out["stroke_style"] = json!(paint.stroke.map(|s| s.style().name()));
    if let (Some(into), Some(extra)) = (out.as_object_mut(), report.as_object_mut()) {
        into.append(extra);
    }
    Ok(out)
}

fn is_closed(shape: &Shape) -> bool {
    matches!(
        shape.path().last(),
        Some(flare_document::PathSegment::Close)
    )
}

#[tool_router(router = shape_tools, vis = "pub(super)")]
impl FlareServer {
    #[tool(
        description = "Draw an oval filling the box at `x`, `y`, `width` by `height`, as the Oval tool does: it joins the layer's keyframe at `start` as one more element, or starts a keyframe of `duration` frames there, in the layer given or the topmost that can take it. `merge` (or `object_drawing: false`) is Merge Drawing, as for `draw_rect`; the reply names the `stroke_style` pattern when there is an outline and `elements` lists where its pieces went. A box with no size is refused. One undo step (needs write access)."
    )]
    fn draw_oval(&self, Parameters(args): Parameters<DrawOval>) -> Outcome {
        self.write(args.look.expected_revision, |state| {
            let paint = paint(&args.look, true)?;
            let shape = shape_tools::oval(args.x, args.y, args.width, args.height, &paint)
                .map_err(|e| e.to_string())?;
            place(state, &args.look, shape, &paint, json!({ "shape": "oval" }))
        })
    }

    #[tool(
        description = "Draw a regular polygon of `sides` corners around `center`, or with `inner` (the inner radius as a fraction, 0.05 to 0.95, of `radius`) a star of `sides` points, as the PolyStar tool does. `rotation` turns the first corner clockwise from straight up, in degrees. Placement, `merge` / `object_drawing` and the reply are as for `draw_oval`. Fewer than 3 or more than 64 sides, or no radius, are refused. One undo step (needs write access)."
    )]
    fn draw_polystar(&self, Parameters(args): Parameters<DrawPolystar>) -> Outcome {
        self.write(args.look.expected_revision, |state| {
            let paint = paint(&args.look, true)?;
            let sides = args.sides.unwrap_or(5);
            let shape = shape_tools::polystar(
                (args.center[0], args.center[1]),
                args.radius,
                sides,
                args.rotation.unwrap_or(0.0),
                args.inner,
                &paint,
            )
            .map_err(|e| e.to_string())?;
            let kind = if args.inner.is_some() {
                "star"
            } else {
                "polygon"
            };
            place(
                state,
                &args.look,
                shape,
                &paint,
                json!({ "shape": kind, "sides": sides }),
            )
        })
    }

    #[tool(
        description = "Draw with the Pen tool: `points` are clicks in order, each with an optional `handle` (where the drag from it went) that curves the path after it. `closed` (or a last point on the first point of a path of three or more) makes a filled shape; open, it is a line in `stroke`, or in `color` when there is no stroke. Placement, `merge` / `object_drawing` and the reply (with `closed` and `points`) are as for `draw_oval`. Fewer than two points (three when closed), more than 10000, or a point after a closing one are refused. One undo step (needs write access)."
    )]
    fn draw_pen(&self, Parameters(args): Parameters<DrawPen>) -> Outcome {
        self.write(args.look.expected_revision, |state| {
            let closed = args.closed.unwrap_or(false);
            let clicks: Vec<PenClick> = args
                .points
                .iter()
                .map(|p| PenClick {
                    at: (p.x, p.y),
                    handle: p.handle.map(|[x, y]| (x, y)),
                })
                .collect();
            let mut paint = paint(&args.look, closed)?;
            let mut shape = shape_tools::pen(&clicks, closed, &paint).map_err(|e| e.to_string())?;
            let mut closed = is_closed(&shape);
            if closed && !args.closed.unwrap_or(false) {
                // A last click on the first point closed it: a filled shape, not a line.
                paint = self::paint(&args.look, true)?;
                shape = shape_tools::pen(&clicks, true, &paint).map_err(|e| e.to_string())?;
                closed = true;
            }
            place(
                state,
                &args.look,
                shape,
                &paint,
                json!({ "shape": "pen", "points": clicks.len(), "closed": closed }),
            )
        })
    }
}
