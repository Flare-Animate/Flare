//! `flare draw pen|oval|polystar`: the Pen, Oval and PolyStar tools on the command line, drawn
//! into a layer of the first scene as `draw-rect` and `draw-polygon` draw. The shapes are
//! `flare_tools::shape_tools`, the same the MCP server draws; this parses arguments and prints.

use std::num::NonZeroU32;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use clap::{Args, Subcommand};
use flare_document::{Shape, Stroke};
use flare_tools::ops::{self, Target};
use flare_tools::primitive;
use flare_tools::shape_tools::{self, Paint};
use serde_json::{Value, json};

use crate::project::{commit_session, first_scene_layer, open_session, rect_style};

#[derive(Subcommand)]
pub enum DrawCommand {
    /// The Pen: click points, with a handle on a point to curve the path after it. Closed, it is
    /// a filled shape; open, a stroked line. One undo step.
    Pen(PenArgs),
    /// The Oval: the ellipse that fills the box X Y W H. One undo step.
    Oval(OvalArgs),
    /// The PolyStar: a regular polygon, or with --inner a star, around a center. One undo step.
    Polystar(PolystarArgs),
    /// The Rectangle Primitive: a rectangle whose corner radii stay editable (`primitive set`).
    /// One undo step.
    RectPrimitive(RectPrimitiveArgs),
    /// The Oval Primitive: an oval whose start and end angles and inner radius stay editable
    /// (`primitive set`). One undo step.
    OvalPrimitive(OvalPrimitiveArgs),
}

#[derive(Args)]
pub struct RectPrimitiveArgs {
    #[command(flatten)]
    look: Look,
    #[arg(long, num_args = 4, value_names = ["X", "Y", "W", "H"], allow_negative_numbers = true, required = true)]
    rect: Vec<f64>,
    /// The radius of every corner (stage units; negative turns the corners inwards).
    #[arg(long, allow_negative_numbers = true, conflicts_with = "radii")]
    radius: Option<f64>,
    /// Each corner's radius, top-left, top-right, bottom-right, bottom-left.
    #[arg(long, num_args = 4, value_names = ["TL", "TR", "BR", "BL"], allow_negative_numbers = true)]
    radii: Option<Vec<f64>>,
}

#[derive(Args)]
pub struct OvalPrimitiveArgs {
    #[command(flatten)]
    look: Look,
    #[arg(long, num_args = 4, value_names = ["X", "Y", "W", "H"], allow_negative_numbers = true, required = true)]
    rect: Vec<f64>,
    /// Where the arc starts, in degrees clockwise from three o'clock (0 to 360). Not --start,
    /// which is the frame.
    #[arg(long = "arc-start", default_value_t = 0.0)]
    arc_start: f64,
    /// Where the arc ends, in degrees (equal to --arc-start: the whole oval).
    #[arg(long = "arc-end", default_value_t = 0.0)]
    arc_end: f64,
    /// The hole's radius as a percentage of the oval's (0 to 99).
    #[arg(long, default_value_t = 0.0)]
    inner: f64,
    /// Leave the part of the oval as an open arc: a line with no fill (needs --stroke).
    #[arg(long)]
    open: bool,
}

/// Where the shape goes and how it is painted; the same options as `draw-rect`.
#[derive(Args)]
pub struct Look {
    path: PathBuf,
    /// Fill color RRGGBB or RRGGBBAA.
    #[arg(long, default_value = "000000")]
    color: String,
    /// Outline color RRGGBB or RRGGBBAA (no outline when omitted; an open pen path uses --color
    /// for its line then).
    #[arg(long)]
    stroke: Option<String>,
    /// Outline width in document units.
    #[arg(long, default_value_t = 2.0)]
    stroke_width: f64,
    /// Outline pattern: solid, dashed, dotted, stipple, hatched, ragged, herringbone, rope or zigzag.
    #[arg(long)]
    stroke_style: Option<String>,
    #[arg(long, default_value_t = 0)]
    start: u32,
    #[arg(long, default_value_t = 1)]
    duration: u32,
    #[arg(long)]
    layer: Option<uuid::Uuid>,
    /// Merge Drawing: the shape cuts and joins the layer's merged drawing, as with Object Drawing
    /// off. Without it, a drawing object.
    #[arg(long)]
    merge: bool,
    #[command(flatten)]
    fill: crate::draw_fill::DrawFill,
}

#[derive(Args)]
pub struct PenArgs {
    #[command(flatten)]
    look: Look,
    /// A point of the path, X Y; give at least two (three when closed), in order.
    #[arg(long = "point", num_args = 2, value_names = ["X", "Y"], allow_negative_numbers = true, required = true)]
    points: Vec<f64>,
    /// A handle on a point, INDEX,X,Y: where the drag from that point (counted from 0) went.
    #[arg(long = "handle", value_name = "INDEX,X,Y", allow_hyphen_values = true)]
    handles: Vec<String>,
    /// Close the path back to its first point, which fills it.
    #[arg(long)]
    closed: bool,
}

#[derive(Args)]
pub struct OvalArgs {
    #[command(flatten)]
    look: Look,
    #[arg(long, num_args = 4, value_names = ["X", "Y", "W", "H"], allow_negative_numbers = true, required = true)]
    rect: Vec<f64>,
}

#[derive(Args)]
pub struct PolystarArgs {
    #[command(flatten)]
    look: Look,
    /// The center, X Y.
    #[arg(long, num_args = 2, value_names = ["X", "Y"], allow_negative_numbers = true, required = true)]
    center: Vec<f64>,
    #[arg(long)]
    radius: f64,
    /// Corners, or points of a star: 3 to 64.
    #[arg(long, default_value_t = 5)]
    sides: u32,
    /// Degrees clockwise from straight up that the first corner points.
    #[arg(long, default_value_t = 0.0, allow_negative_numbers = true)]
    rotation: f64,
    /// Make a star whose inner radius is this fraction (0.05 to 0.95) of the outer one.
    #[arg(long)]
    inner: Option<f64>,
}

pub fn run(op: DrawCommand) -> Result<Value> {
    match op {
        DrawCommand::Oval(args) => {
            let [x, y, w, h] = args.rect[..] else {
                bail!("--rect takes X Y W H");
            };
            let paint = paint(&args.look, true)?;
            let shape = shape_tools::oval(x, y, w, h, &paint)?;
            place(&args.look, shape, &paint, json!({ "shape": "oval" }))
        }
        DrawCommand::Polystar(args) => {
            let [x, y] = args.center[..] else {
                bail!("--center takes X Y");
            };
            let paint = paint(&args.look, true)?;
            let shape = shape_tools::polystar(
                (x, y),
                args.radius,
                args.sides,
                args.rotation,
                args.inner,
                &paint,
            )?;
            let kind = if args.inner.is_some() {
                "star"
            } else {
                "polygon"
            };
            place(
                &args.look,
                shape,
                &paint,
                json!({ "shape": kind, "sides": args.sides }),
            )
        }
        DrawCommand::RectPrimitive(args) => {
            let [x, y, w, h] = args.rect[..] else {
                bail!("--rect takes X Y W H");
            };
            let radii = match (args.radius, &args.radii) {
                (Some(r), _) => [r; 4],
                (None, Some(list)) => list[..]
                    .try_into()
                    .map_err(|_| anyhow::anyhow!("--radii takes 4 values"))?,
                (None, None) => [0.0; 4],
            };
            let paint = paint(&args.look, true)?;
            let primitive = flare_document::Primitive::Rect { w, h, radii };
            let shape = primitive::draw(primitive, x, y, &paint)?;
            place(
                &args.look,
                shape,
                &paint,
                json!({ "shape": "rect_primitive" }),
            )
        }
        DrawCommand::OvalPrimitive(args) => {
            let [x, y, w, h] = args.rect[..] else {
                bail!("--rect takes X Y W H");
            };
            if !(0.0..=99.0).contains(&args.inner) {
                bail!("--inner is between 0 and 99 per cent of the radius");
            }
            let paint = paint(&args.look, !args.open)?;
            let primitive = flare_document::Primitive::Oval {
                w,
                h,
                start: args.arc_start,
                end: args.arc_end,
                inner: args.inner / 100.0,
                closed: !args.open,
            };
            let shape = primitive::draw(primitive, x, y, &paint)?;
            place(
                &args.look,
                shape,
                &paint,
                json!({ "shape": "oval_primitive", "open": args.open }),
            )
        }
        DrawCommand::Pen(args) => {
            if !args.points.len().is_multiple_of(2) {
                bail!("each --point takes an X and a Y");
            }
            let points: Vec<(f64, f64)> = args.points.chunks(2).map(|c| (c[0], c[1])).collect();
            let handles = args
                .handles
                .iter()
                .map(|text| parse_handle(text))
                .collect::<Result<Vec<_>>>()?;
            let clicks = shape_tools::with_handles(&points, &handles)?;
            let mut paint = paint(&args.look, args.closed)?;
            let mut shape = shape_tools::pen(&clicks, args.closed, &paint)?;
            let mut closed = matches!(
                shape.path().last(),
                Some(flare_document::PathSegment::Close)
            );
            if closed && !args.closed {
                // A last click on the first point closed it: a filled shape, not a line.
                paint = self::paint(&args.look, true)?;
                shape = shape_tools::pen(&clicks, true, &paint)?;
                closed = true;
            }
            place(
                &args.look,
                shape,
                &paint,
                json!({ "shape": "pen", "points": points.len(), "closed": closed }),
            )
        }
    }
}

fn parse_handle(text: &str) -> Result<(usize, (f64, f64))> {
    let parts: Vec<&str> = text.split(',').collect();
    let [index, x, y] = parts[..] else {
        bail!("a --handle is INDEX,X,Y, not {text:?}");
    };
    Ok((
        index
            .trim()
            .parse()
            .context("a handle's index is a whole number")?,
        (
            x.trim().parse().context("a handle's X is a number")?,
            y.trim().parse().context("a handle's Y is a number")?,
        ),
    ))
}

/// The fill and outline the options describe. An open pen path (`filled` false) is a line, so with
/// no `--stroke` it takes `--color` for the line.
fn paint(look: &Look, filled: bool) -> Result<Paint> {
    let outline = look.stroke.as_deref().or(if filled {
        None
    } else {
        Some(look.color.as_str())
    });
    let style = rect_style(
        &look.color,
        outline,
        look.stroke_width,
        look.stroke_style.as_deref(),
    )?;
    let stroke = style
        .stroke
        .map(|(width, color)| Stroke::new(width, color).map(|s| s.with_style(style.stroke_style)))
        .transpose()?;
    if stroke.is_none() && look.stroke_style.is_some() {
        bail!("a stroke style needs a stroke color");
    }
    Ok(Paint {
        fill: style.fill,
        stroke,
    })
}

/// Draws `shape` as `draw-rect` draws a rectangle, and reports where it went.
fn place(look: &Look, shape: Shape, paint: &Paint, mut report: Value) -> Result<Value> {
    let mut session = open_session(&look.path)?;
    let shape = look.fill.apply(session.document(), shape)?;
    let (scene, target) = match look.layer {
        Some(id) => {
            let (scene, layer) = first_scene_layer(&session, Some(id))?;
            (scene, Target::Layer(layer))
        }
        None => {
            let scene = session
                .document()
                .scenes()
                .first()
                .context("document has no scene")?
                .id();
            (scene, Target::Default)
        }
    };
    let duration = NonZeroU32::new(look.duration).context("duration must be at least 1")?;
    let plan = ops::draw_shapes(
        session.document(),
        scene,
        target,
        look.start,
        Some(duration),
        vec![shape.merged(look.merge)],
        "Layer 1",
    )
    .context("cannot draw")?;
    let elements: Vec<usize> = plan.placed.iter().map(|at| at.element).collect();
    session.apply(plan.commands)?;
    commit_session(&session, &look.path)?;
    report["drawn"] = json!(true);
    report["layer"] = json!(plan.layer.as_uuid());
    report["element"] = json!(elements.first().copied().unwrap_or(0));
    report["elements"] = json!(elements);
    report["object_drawing"] = json!(!look.merge);
    report["stroke_style"] = json!(paint.stroke.map(|s| s.style().name()));
    Ok(report)
}
