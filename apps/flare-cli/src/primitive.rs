//! `flare primitive`: a Rectangle or Oval Primitive's options on the command line, as Properties
//! sets them. `set` changes them and draws the outline again (one undo step); `show` reads them.
//! The change is `flare_tools::primitive`, the same the desktop app and the MCP server make.

use anyhow::{Context, Result, bail};
use clap::{Args, Subcommand};
use flare_tools::ops::SpanRef;
use flare_tools::primitive::{self, Change};
use serde_json::{Value, json};

use crate::project::{commit_session, first_scene_layer, open_session};

#[derive(Subcommand)]
pub enum PrimitiveCommand {
    /// Change a primitive's options and draw its outline again from them. An option the kind does
    /// not have is refused. An edited outline is no longer a primitive, and says so.
    Set(SetArgs),
    /// Read a primitive's options without changing the file.
    Show(TargetArgs),
    /// Break Apart: the outline becomes an ordinary shape with the same place, and no options.
    /// One undo step. A shape that is not a live primitive is refused.
    BreakApart(TargetArgs),
}

/// Which element: the keyframe at `--at`, its layer (else the first) and the element in it.
#[derive(Args)]
pub struct TargetArgs {
    pub path: std::path::PathBuf,
    /// The first frame of the keyframe holding the primitive.
    #[arg(long)]
    pub at: u32,
    /// The layer; without it, the first layer.
    #[arg(long)]
    pub layer: Option<uuid::Uuid>,
    /// Which of the keyframe's elements, counted from 0 at the bottom.
    #[arg(long, default_value_t = 0)]
    pub element: usize,
}

#[derive(Args)]
pub struct SetArgs {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Width and height of the box the outline is centred in.
    #[arg(long)]
    pub w: Option<f64>,
    #[arg(long)]
    pub h: Option<f64>,
    /// A Rectangle's radius for every corner.
    #[arg(long, allow_negative_numbers = true, conflicts_with = "radii")]
    pub radius: Option<f64>,
    /// A Rectangle's radius for each corner, top-left, top-right, bottom-right, bottom-left.
    #[arg(long, num_args = 4, value_names = ["TL", "TR", "BR", "BL"], allow_negative_numbers = true)]
    pub radii: Option<Vec<f64>>,
    /// An Oval's start angle, degrees clockwise from three o'clock.
    #[arg(long)]
    pub start: Option<f64>,
    /// An Oval's end angle, degrees.
    #[arg(long)]
    pub end: Option<f64>,
    /// An Oval's hole, as a percentage of its radius (0 to 99).
    #[arg(long)]
    pub inner: Option<f64>,
    /// Close the Oval's part (the default for a new one); `--open` leaves an open arc.
    #[arg(long, conflicts_with = "open")]
    pub close: bool,
    /// Leave the Oval's part as an open arc, which has no fill and needs a stroke.
    #[arg(long)]
    pub open: bool,
}

pub fn run(op: PrimitiveCommand) -> Result<Value> {
    match op {
        PrimitiveCommand::Set(args) => set(&args),
        PrimitiveCommand::Show(args) => show(&args),
        PrimitiveCommand::BreakApart(args) => break_apart(&args),
    }
}

fn target_at(
    session: &flare_history::EditorSession,
    target: &TargetArgs,
) -> Result<(flare_core::SceneId, SpanRef)> {
    let (scene, layer) = first_scene_layer(session, target.layer)?;
    Ok((
        scene,
        SpanRef {
            layer,
            start: target.at,
            element: target.element,
        },
    ))
}

fn set(args: &SetArgs) -> Result<Value> {
    let mut session = open_session(&args.target.path)?;
    let (scene, at) = target_at(&session, &args.target)?;
    let radii = match (args.radius, &args.radii) {
        (Some(r), _) => Some([r; 4]),
        (None, Some(list)) => Some(list[..].try_into().context("--radii takes 4 values")?),
        (None, None) => None,
    };
    let change = Change {
        w: args.w,
        h: args.h,
        radii,
        start: args.start,
        end: args.end,
        // The command line counts the hole in per cent, the model as a share of the radius.
        inner: match args.inner {
            Some(p) if !(0.0..=99.0).contains(&p) => {
                bail!("--inner is between 0 and 99 per cent of the radius")
            }
            Some(p) => Some(p / 100.0),
            None => None,
        },
        closed: if args.open {
            Some(false)
        } else if args.close {
            Some(true)
        } else {
            None
        },
    };
    let commands = primitive::apply(session.document(), scene, at, change)?;
    let changed = !commands.is_empty();
    session.apply(commands)?;
    if changed {
        commit_session(&session, &args.target.path)?;
    }
    let (now, _) = primitive::primitive_at(session.document(), scene, at)
        .context("the element is not a Rectangle or Oval Primitive")?;
    Ok(json!({ "frame": args.target.at, "changed": changed, "primitive": primitive_json(&now) }))
}

fn break_apart(args: &TargetArgs) -> Result<Value> {
    let mut session = open_session(&args.path)?;
    let (scene, at) = target_at(&session, args)?;
    let commands = primitive::break_apart(session.document(), scene, at)
        .context("the element is not a Rectangle or Oval Primitive")?;
    session.apply(commands)?;
    commit_session(&session, &args.path)?;
    Ok(json!({ "frame": args.at, "changed": true, "primitive": null }))
}

fn show(args: &TargetArgs) -> Result<Value> {
    let session = open_session(&args.path)?;
    let (scene, at) = target_at(&session, args)?;
    let (now, _) = primitive::primitive_at(session.document(), scene, at)
        .context("the element is not a Rectangle or Oval Primitive")?;
    Ok(json!({ "frame": args.at, "primitive": primitive_json(&now) }))
}

/// A primitive as the command line reports it; an oval's hole in per cent.
fn primitive_json(p: &flare_document::Primitive) -> Value {
    match *p {
        flare_document::Primitive::Rect { w, h, radii } => {
            json!({ "kind": "rect", "w": w, "h": h, "radii": radii })
        }
        flare_document::Primitive::Oval {
            w,
            h,
            start,
            end,
            inner,
            closed,
        } => json!({
            "kind": "oval", "w": w, "h": h, "start": start, "end": end,
            "inner": inner * 100.0, "close": closed,
        }),
    }
}
