//! `flare fill`: a shape's fill as a gradient (linear or radial, with its stops and spread) or as
//! a picture from the library. The change is `flare_tools::paint::set_fill`, the same function the
//! desktop app and the MCP server call; this parses the arguments and prints what was done.

use std::path::PathBuf;

use anyhow::{Result, anyhow};
use clap::{Args, Subcommand};
use flare_core::BitmapId;
use flare_tools::ops::SpanRef;
use flare_tools::paint::{
    FillSpec, parse_kind, parse_matrix, parse_point, parse_spread, parse_stop, set_fill,
};
use serde_json::{Value, json};
use uuid::Uuid;

/// A shape's fill: a gradient (linear or radial, with its stops and spread) or a library picture.
#[derive(Subcommand)]
pub enum FillCommand {
    /// Paint the shape with a gradient: linear or radial, `--stop` once per colour stop (2 to 15,
    /// offsets in order), and a `--spread` beyond its ends.
    Gradient(GradientArgs),
    /// Paint the shape with a picture from the library, tiled or shown once in its rectangle.
    Bitmap(BitmapArgs),
}

/// Where the shape is: the keyframe's first frame, its layer and the element in it.
#[derive(Args)]
pub struct Target {
    pub path: PathBuf,
    /// The first frame of the shape's keyframe.
    #[arg(long)]
    pub at: u32,
    #[arg(long)]
    pub layer: Option<Uuid>,
    /// Which of the keyframe's elements, counted from 0 at the bottom.
    #[arg(long, default_value_t = 0)]
    pub element: usize,
}

#[derive(Args)]
pub struct GradientArgs {
    #[command(flatten)]
    pub target: Target,
    /// linear or radial.
    #[arg(long, value_parser = parse_kind, default_value = "linear")]
    pub kind: flare_document::GradientKind,
    /// Linear: the start point; radial: the centre. As x,y in document units.
    #[arg(long, value_parser = parse_point, allow_hyphen_values = true, required_unless_present = "angle")]
    pub from: Option<flare_core::DocumentPoint>,
    /// Linear: the end point; radial: a point on the edge, whose distance from the centre is the
    /// radius.
    #[arg(long, value_parser = parse_point, allow_hyphen_values = true, required_unless_present = "angle")]
    pub to: Option<flare_core::DocumentPoint>,
    /// Linear only, in place of --from and --to: lay the gradient across the shape's bounds at
    /// this angle in degrees (0 left to right, 90 top to bottom).
    #[arg(long, allow_hyphen_values = true, conflicts_with_all = ["from", "to"])]
    pub angle: Option<f64>,
    /// With --angle: how far it runs, as a percent of corner to corner along the angle (1 to
    /// 400); 100 reaches the bounds.
    #[arg(long, default_value_t = 100.0, requires = "angle")]
    pub length: f64,
    /// One colour stop, OFFSET:#RRGGBB or OFFSET:#RRGGBBAA; repeat it for each stop.
    #[arg(long = "stop", value_parser = parse_stop, required = true)]
    pub stops: Vec<flare_document::GradientStop>,
    /// What lies beyond the ends: pad, reflect or repeat.
    #[arg(long, value_parser = parse_spread, default_value = "pad")]
    pub spread: flare_document::Spread,
}

#[derive(Args)]
pub struct BitmapArgs {
    #[command(flatten)]
    pub target: Target,
    /// The library bitmap's id.
    #[arg(long)]
    pub bitmap: Uuid,
    /// The picture's placement: six numbers, a,b,c,d,e,f (the pixels to the shape's space).
    #[arg(long, value_parser = parse_matrix, allow_hyphen_values = true, default_value = "1,0,0,1,0,0")]
    pub matrix: flare_core::Transform2D,
    /// Repeat the picture across the shape.
    #[arg(long)]
    pub tiled: bool,
    /// Sample the picture smoothly when it is scaled, rather than showing its pixels.
    #[arg(long)]
    pub smooth: bool,
}

pub fn run(op: FillCommand) -> Result<Value> {
    match op {
        FillCommand::Gradient(args) => gradient(&args),
        FillCommand::Bitmap(args) => bitmap(&args),
    }
}

fn gradient(args: &GradientArgs) -> Result<Value> {
    let spec = match (args.angle, args.from, args.to) {
        (Some(_), _, _) if args.kind != flare_document::GradientKind::Linear => {
            return Err(anyhow!(
                "--angle makes a linear gradient; a radial one has no angle"
            ));
        }
        (Some(degrees), _, _) => FillSpec::AngledGradient {
            degrees,
            length_percent: args.length,
            spread: args.spread,
            stops: args.stops.clone(),
        },
        (None, Some(from), Some(to)) => FillSpec::Gradient {
            kind: args.kind,
            from,
            to,
            spread: args.spread,
            stops: args.stops.clone(),
        },
        _ => return Err(anyhow!("a gradient needs --from and --to, or --angle")),
    };
    apply(&args.target, &spec)
}

fn bitmap(args: &BitmapArgs) -> Result<Value> {
    let spec = FillSpec::Bitmap {
        bitmap: BitmapId::from_uuid(args.bitmap),
        transform: args.matrix,
        tiled: args.tiled,
        smooth: args.smooth,
    };
    apply(&args.target, &spec)
}

fn apply(target: &Target, spec: &FillSpec) -> Result<Value> {
    let mut session = crate::project::open_session(&target.path)?;
    let (scene, layer) = crate::project::first_scene_layer(&session, target.layer)?;
    let at = SpanRef {
        layer,
        start: target.at,
        element: target.element,
    };
    let changed = match set_fill(session.document(), scene, at, spec).map_err(|e| anyhow!(e))? {
        Some(commands) => {
            session.apply(commands)?;
            crate::project::commit_session(&session, &target.path)?;
            true
        }
        None => false,
    };
    Ok(json!({ "frame": target.at, "changed": changed }))
}
