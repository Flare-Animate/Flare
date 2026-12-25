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
    /// Keep the stroke's width profile under a name, in the settings file (not the project), so
    /// `profile --saved` can give it to any stroke. At most 32 names, 40 characters each.
    #[command(name = "save-profile")]
    SaveProfile(SaveProfileArgs),
    /// The saved profiles, by name, read from the settings file.
    #[command(name = "saved")]
    Saved,
    /// Take a saved profile out of the settings file.
    #[command(name = "forget-profile")]
    Forget(ForgetArgs),
}

#[derive(Args)]
pub struct SaveProfileArgs {
    #[command(flatten)]
    pub target: Target,
    /// The name to keep the profile under.
    #[arg(long)]
    pub name: String,
}

#[derive(Args)]
pub struct ForgetArgs {
    /// The saved profile to forget.
    pub name: String,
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
    #[arg(long, required_unless_present = "saved", conflicts_with = "saved")]
    pub preset: Option<String>,
    /// A profile saved under this name (`save-profile`), instead of a built-in one.
    #[arg(long, conflicts_with = "preset")]
    pub saved: Option<String>,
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
            let action = match (args.preset.as_deref(), args.saved.as_deref()) {
                (_, Some(name)) => {
                    let list = crate::saved_widths::load()?;
                    let profile = flare_tools::width::saved::find(&list, name)
                        .and_then(|p| p.profile())
                        .ok_or_else(|| anyhow!("Width: no saved profile named '{}'", name.trim()))?;
                    WidthAction::Saved(profile)
                }
                (Some("uniform"), None) => WidthAction::Uniform,
                (Some(name), None) => WidthAction::Preset(
                    flare_document::ProfilePreset::from_key(name)
                        .ok_or_else(|| anyhow!("Width: no profile named '{name}' (taper-both, taper-start, taper-end, bulge, pinch, uniform)"))?,
                ),
                (None, None) => return Err(anyhow!("Width: give --preset or --saved")),
            };
            (args.target, action)
        }
        WidthCommand::SaveProfile(args) => {
            return crate::project::save_profile(&target_of(args.target), &args.name);
        }
        WidthCommand::Saved => return crate::project::saved_profiles(),
        WidthCommand::Forget(args) => return crate::project::forget_profile(&args.name),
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
