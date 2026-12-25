//! `flare deform`: a grid or a bend line that bends vector artwork, on the instance in a keyframe
//! (its symbol's artwork, in the symbol's space) or on the keyframe itself (everything it holds,
//! in the layer's space). The work is `flare_tools::deformer`'s; this parses and prints.

use std::path::PathBuf;

use anyhow::{Result, bail};
use clap::{Args, Subcommand};
use flare_tools::deformer::{self, Direction, Target};
use flare_tools::ops::SpanRef;
use glamx::DVec2;
use serde_json::{Value, json};
use uuid::Uuid;

#[derive(Subcommand)]
pub enum DeformCommand {
    /// Put a grid of COLUMNS by ROWS (2 to 16 each) at rest over the artwork, in place of any
    /// deformer it had.
    Grid {
        #[command(flatten)]
        target: Where,
        #[arg(long, default_value_t = 4)]
        columns: usize,
        #[arg(long, default_value_t = 4)]
        rows: usize,
    },
    /// Put a straight bend line of POINTS (2 to 32) at rest through the middle of the artwork,
    /// end to end: a rubber hose arm bends along it.
    Bend {
        #[command(flatten)]
        target: Where,
        #[arg(long, default_value_t = 4)]
        points: usize,
        /// auto (along the longer side), horizontal or vertical.
        #[arg(long, default_value = "auto")]
        direction: String,
    },
    /// Move point INDEX of the deformer (a grid's counted row by row from the top left, a bend
    /// line's from its start) to X,Y, in the space it works in.
    Move {
        #[command(flatten)]
        target: Where,
        #[arg(long)]
        point: usize,
        #[arg(long, value_parser = parse_point, allow_hyphen_values = true)]
        to: DVec2,
    },
    /// Pose the deformer from its rest pose as a preset says: squash, stretch, lean-left,
    /// lean-right, bulge or pinch for a grid; straight, c, reversed-c, s or z for a bend line.
    Preset {
        #[command(flatten)]
        target: Where,
        #[arg(long)]
        name: String,
    },
    /// Make bend line point POINT pass as KIND: auto (smooth on its own), corner, smooth or cusp
    /// (the last two with handles, starting from the curve's). On a grid point, auto takes its
    /// own handles away and any other kind gives it the ones it shows.
    Vertex {
        #[command(flatten)]
        target: Where,
        #[arg(long)]
        point: usize,
        #[arg(long)]
        kind: String,
    },
    /// Move handle SIDE of point POINT to X,Y, in the space the deformer works in: in or out on a
    /// bend line, left, right, up or down on a grid (the opposite handle turns to stay in line).
    Handle {
        #[command(flatten)]
        target: Where,
        #[arg(long)]
        point: usize,
        #[arg(long)]
        side: String,
        #[arg(long, value_parser = parse_point, allow_hyphen_values = true)]
        to: DVec2,
    },
    /// Take the deformer off: the artwork is drawn as it is.
    Remove {
        #[command(flatten)]
        target: Where,
    },
    /// Print the deformer: its kind, its points at rest and posed.
    Show {
        #[command(flatten)]
        target: Where,
    },
}

/// Which deformer: the keyframe's first frame, its layer, and the instance or the keyframe.
#[derive(Args)]
pub struct Where {
    pub path: PathBuf,
    /// The first frame of the keyframe.
    #[arg(long)]
    pub at: u32,
    #[arg(long)]
    pub layer: Option<Uuid>,
    /// Which of the keyframe's elements is the instance, counted from 0 at the bottom.
    #[arg(long, default_value_t = 0)]
    pub element: usize,
    /// instance (the symbol instance's own, which follows it) or keyframe (everything the
    /// keyframe holds, together).
    #[arg(long, default_value = "instance")]
    pub on: String,
}

fn parse_point(text: &str) -> Result<DVec2, String> {
    let parts: Vec<f64> = text
        .split(',')
        .map(|part| {
            part.trim()
                .parse::<f64>()
                .map_err(|e| format!("{part:?}: {e}"))
        })
        .collect::<Result<_, _>>()?;
    match parts.as_slice() {
        [x, y] if x.is_finite() && y.is_finite() => Ok(DVec2::new(*x, *y)),
        _ => Err(format!("{text:?}: give a point as x,y")),
    }
}

pub fn run(command: DeformCommand) -> Result<Value> {
    let place = match &command {
        DeformCommand::Grid { target, .. }
        | DeformCommand::Bend { target, .. }
        | DeformCommand::Move { target, .. }
        | DeformCommand::Preset { target, .. }
        | DeformCommand::Vertex { target, .. }
        | DeformCommand::Handle { target, .. }
        | DeformCommand::Remove { target }
        | DeformCommand::Show { target } => target,
    };
    let mut session = crate::project::open_session(&place.path)?;
    let (scene, layer) = crate::project::first_scene_layer(&session, place.layer)?;
    let at = SpanRef {
        layer,
        start: place.at,
        element: place.element,
    };
    let target = match place.on.as_str() {
        "instance" => Target::Instance(at),
        "keyframe" => Target::Keyframe(at),
        other => bail!("--on takes instance or keyframe, not {other:?}"),
    };
    let document = session.document();
    let commands = match &command {
        DeformCommand::Grid { columns, rows, .. } => {
            let grid = deformer::new_grid(document, scene, target, *columns, *rows)?;
            deformer::set_deformer(document, scene, target, Some(grid))?
        }
        DeformCommand::Bend {
            points, direction, ..
        } => {
            let direction = Direction::from_name(direction)?;
            let bend = deformer::new_bend(document, scene, target, *points, direction)?;
            deformer::set_deformer(document, scene, target, Some(bend))?
        }
        DeformCommand::Move { point, to, .. } => {
            deformer::move_point(document, scene, target, *point, *to)?
        }
        DeformCommand::Preset { name, .. } => {
            let preset = deformer::Preset::from_name(name).map_err(anyhow::Error::msg)?;
            deformer::apply_preset(document, scene, target, preset)?
        }
        DeformCommand::Vertex { point, kind, .. } => {
            let kind = deformer::vertex_kind_named(kind).map_err(anyhow::Error::msg)?;
            deformer::set_vertex_kind(document, scene, target, *point, kind)?
        }
        DeformCommand::Handle {
            point, side, to, ..
        } => {
            let side = deformer::handle_side_named(side).map_err(anyhow::Error::msg)?;
            deformer::move_handle(document, scene, target, *point, side, *to)?
        }
        DeformCommand::Remove { .. } => deformer::set_deformer(document, scene, target, None)?,
        DeformCommand::Show { .. } => None,
    };
    let changed = commands.is_some();
    if let Some(commands) = commands {
        session.apply(commands)?;
        crate::project::commit_session(&session, &place.path)?;
    }
    let now = deformer::deformer_at(session.document(), scene, target)?;
    Ok(json!({
        "frame": place.at,
        "on": place.on,
        "changed": changed,
        "deformer": deformer::describe(now.as_ref()),
    }))
}
