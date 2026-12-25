//! `flare hint`: shape hints, the points that steer a shape tween's morph (Animate's shape hints).
//! Each edit is one undo step, and `show` reads the hints without changing the file. A frame names
//! the tween: a frame inside a shape tween, or the keyframe it ends on.

use anyhow::Result;
use clap::{Args, Subcommand};
use flare_tools::hints::HintSide;
use serde_json::Value;

use crate::project::{HintAction, HintTarget, hint_edit, hint_show};

/// Shape hints on a shape tween.
#[derive(Subcommand)]
pub enum HintCommand {
    /// Add a hint at the centre of both shapes; it is unplaced until moved onto an edge.
    #[command(name = "add")]
    Add(TargetArgs),
    /// Move one end of hint LETTER to (x, y), snapped to the nearest point on that keyframe's
    /// outline. A hint is placed, and steers the morph, when both its ends are on their outlines.
    #[command(name = "move")]
    Move(MoveArgs),
    /// Remove hint LETTER; the later letters move down one.
    #[command(name = "remove")]
    Remove(RemoveArgs),
    /// Remove every hint of the shape tween.
    #[command(name = "clear")]
    Clear(TargetArgs),
    /// List the hints and whether each is placed, without changing the file.
    #[command(name = "show")]
    Show(TargetArgs),
}

/// Which shape tween: the project file, a frame of the tween (or the keyframe it ends on), and the
/// layer (the first layer when left out).
#[derive(Args)]
pub struct TargetArgs {
    pub path: std::path::PathBuf,
    /// A frame inside the shape tween, or the first frame of the keyframe it ends on.
    #[arg(long)]
    pub at: u32,
    /// The layer; without it, the first layer.
    #[arg(long)]
    pub layer: Option<uuid::Uuid>,
}

#[derive(Args)]
pub struct MoveArgs {
    #[command(flatten)]
    pub target: TargetArgs,
    /// The hint's letter, a to z.
    #[arg(long)]
    pub letter: String,
    /// Which end: start (on the keyframe the tween starts at) or end (on the one it ends on).
    #[arg(long, value_parser = ["start", "end"])]
    pub side: String,
    #[arg(long, allow_negative_numbers = true)]
    pub x: f64,
    #[arg(long, allow_negative_numbers = true)]
    pub y: f64,
}

#[derive(Args)]
pub struct RemoveArgs {
    #[command(flatten)]
    pub target: TargetArgs,
    /// The hint's letter, a to z.
    #[arg(long)]
    pub letter: String,
}

pub fn run(op: HintCommand) -> Result<Value> {
    match op {
        HintCommand::Add(args) => hint_edit(&target_of(args), &HintAction::Add),
        HintCommand::Move(args) => {
            let side = match args.side.as_str() {
                "end" => HintSide::End,
                _ => HintSide::Start,
            };
            let action = HintAction::Move {
                letter: args.letter,
                side,
                x: args.x,
                y: args.y,
            };
            hint_edit(&target_of(args.target), &action)
        }
        HintCommand::Remove(args) => hint_edit(
            &target_of(args.target),
            &HintAction::Remove {
                letter: args.letter,
            },
        ),
        HintCommand::Clear(args) => hint_edit(&target_of(args), &HintAction::Clear),
        HintCommand::Show(args) => hint_show(&target_of(args)),
    }
}

fn target_of(args: TargetArgs) -> HintTarget {
    HintTarget {
        path: args.path,
        at: args.at,
        layer: args.layer,
    }
}
