//! `flare width`: a stroke's width, varied along its length, as Animate's Width tool varies it:
//! a preset profile, or width points set, moved and removed on a stroked shape. Each change is one
//! undo step, and `show` reads the points without changing the file.

use anyhow::{Result, anyhow};
use clap::{Args, Subcommand};
use serde_json::Value;

use crate::project::{WidthAction, WidthTarget, width_edit, width_show};

/// A stroke's width: a profile, or its width points.
#[derive(Subcommand)]
pub enum WidthCommand {
    /// Give the stroke a built-in profile (taper-both, taper-start, taper-end, bulge, pinch) or
    /// make it uniform again (uniform).
    #[command(name = "profile")]
    Profile(ProfileArgs),
    /// Put a width point at a place along the stroke, or replace the one there. Factors are of
    /// the stroke's width (1 is the width set in Properties); a side left out keeps the width the
    /// stroke has at that place.
    #[command(name = "add-point")]
    Add(AddArgs),
    /// Move width point N along the stroke and set its widths; a value left out stays as it was.
    #[command(name = "move-point")]
    Move(MoveArgs),
    /// Take width point N away; a stroke left with no points is uniform again.
    #[command(name = "remove-point")]
    Remove(RemoveArgs),
    /// List the stroke's width points without changing the file.
    #[command(name = "show")]
    Show(ShowArgs),
}

/// Which stroke: the keyframe at `--at`, its layer and its element.
#[derive(Args)]
pub struct Target {
    pub path: std::path::PathBuf,
    /// The first frame of the keyframe holding the stroke.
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
pub struct ProfileArgs {
    #[command(flatten)]
    pub target: Target,
    /// The profile: taper-both, taper-start, taper-end, bulge, pinch, or uniform.
    #[arg(long, required = true)]
    pub preset: String,
}

#[derive(Args)]
pub struct AddArgs {
    #[command(flatten)]
    pub target: Target,
    /// Where along the stroke, 0 at its start and 1 at its end (by length).
    #[arg(long, allow_negative_numbers = true)]
    pub t: f32,
    /// The half-width on the left of the direction of travel, a factor of the stroke's width.
    #[arg(long)]
    pub left: Option<f32>,
    /// The half-width on the right, a factor of the stroke's width.
    #[arg(long)]
    pub right: Option<f32>,
}

#[derive(Args)]
pub struct MoveArgs {
    #[command(flatten)]
    pub target: Target,
    /// The point to change, counted from 0 in the order along the stroke.
    #[arg(long)]
    pub index: usize,
    /// A new position along the stroke, 0 to 1.
    #[arg(long, allow_negative_numbers = true)]
    pub t: Option<f32>,
    #[arg(long, allow_negative_numbers = true)]
    pub left: Option<f32>,
    #[arg(long, allow_negative_numbers = true)]
    pub right: Option<f32>,
}

#[derive(Args)]
pub struct RemoveArgs {
    #[command(flatten)]
    pub target: Target,
    /// The point to take away, counted from 0.
    #[arg(long)]
    pub index: usize,
}

#[derive(Args)]
pub struct ShowArgs {
    #[command(flatten)]
    pub target: Target,
}

pub fn run(op: WidthCommand) -> Result<Value> {
    let (target, action) = match op {
        WidthCommand::Profile(args) => {
            let action = match args.preset.as_str() {
                "uniform" => WidthAction::Uniform,
                name => WidthAction::Preset(
                    flare_document::ProfilePreset::from_key(name)
                        .ok_or_else(|| anyhow!("Width: no profile named '{name}' (taper-both, taper-start, taper-end, bulge, pinch, uniform)"))?,
                ),
            };
            (args.target, action)
        }
        WidthCommand::Add(args) => (
            args.target,
            WidthAction::Add {
                t: args.t,
                left: args.left,
                right: args.right,
            },
        ),
        WidthCommand::Move(args) => (
            args.target,
            WidthAction::Move {
                index: args.index,
                t: args.t,
                left: args.left,
                right: args.right,
            },
        ),
        WidthCommand::Remove(args) => (args.target, WidthAction::Remove { index: args.index }),
        WidthCommand::Show(args) => {
            return width_show(&target_of(args.target));
        }
    };
    width_edit(&target_of(target), &action)
}

fn target_of(target: Target) -> WidthTarget {
    WidthTarget {
        path: target.path,
        at: target.at,
        layer: target.layer,
        element: target.element,
    }
}
