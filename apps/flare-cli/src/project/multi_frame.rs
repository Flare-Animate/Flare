//! `flare transform-frames`: Edit Multiple Frames from the command line. Everything in a range of
//! frames, on the layers that can be changed, moved, scaled and turned together about the middle
//! of all of it, as one undo step; with `--layer`, that layer's alone. The rules are
//! `flare_tools::multi_frame`'s.

use super::*;
use flare_tools::multi_frame::{RangeTransform, transform_range};

/// What `flare transform-frames` takes.
#[derive(clap::Args)]
pub struct TransformFramesArgs {
    pub path: std::path::PathBuf,
    #[arg(long)]
    pub from: u32,
    #[arg(long)]
    pub to: u32,
    /// Only this layer's frames, as when frames of one layer are selected in the timeline.
    #[arg(long)]
    pub layer: Option<uuid::Uuid>,
    #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
    pub dx: f64,
    #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
    pub dy: f64,
    #[arg(long, default_value_t = 1.0, allow_hyphen_values = true)]
    pub scale_x: f64,
    #[arg(long, default_value_t = 1.0, allow_hyphen_values = true)]
    pub scale_y: f64,
    /// Clockwise, in degrees.
    #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
    pub rotate: f64,
}

pub fn transform_frames(args: &TransformFramesArgs) -> Result<Value> {
    let (path, from, to, layer) = (args.path.as_path(), args.from, args.to, args.layer);
    let how = RangeTransform {
        dx: args.dx,
        dy: args.dy,
        scale_x: args.scale_x,
        scale_y: args.scale_y,
        rotate_degrees: args.rotate,
    };
    let mut session = open(path)?;
    let (scene, target) = first_scene_layer(&session, layer)?;
    let only = layer.map(|_| target);
    let commands = transform_range(session.document(), scene, from, to, only, how).context(
        "nothing to transform: the frames hold nothing on a shown, unlocked layer (or the one \
         asked for), or the transform changes nothing (or scales to zero)",
    )?;
    let count = commands.len();
    session.apply(commands)?;
    commit(&session, path)?;
    Ok(json!({ "from": from, "to": to, "commands": count }))
}
