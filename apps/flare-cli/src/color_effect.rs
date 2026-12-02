//! `flare symbol color-effect`: Animate's Color Effect on the instance in a keyframe. The values
//! are read and set by `flare_tools::color_effect`; this parses and prints.

use std::path::PathBuf;

use anyhow::{Result, anyhow};
use flare_core::Rgba8;
use flare_tools::color_effect::{self, EffectArgs};
use flare_tools::ops::SpanRef;
use serde_json::{Value, json};
use uuid::Uuid;

/// Four numbers for red, green, blue and alpha, separated by commas.
fn channels(text: &str) -> Result<[f64; 4], String> {
    let values: Vec<f64> = text
        .split(',')
        .map(|part| {
            part.trim()
                .parse::<f64>()
                .map_err(|e| format!("{part:?}: {e}"))
        })
        .collect::<Result<_, _>>()?;
    <[f64; 4]>::try_from(values)
        .map_err(|_| format!("{text:?}: give four numbers, red,green,blue,alpha"))
}

fn color(text: &str) -> Result<Rgba8, String> {
    Rgba8::from_hex(text).ok_or_else(|| format!("{text:?} is not a color like #ff8000"))
}

/// What `flare symbol color-effect` takes.
#[derive(clap::Args)]
pub struct ColorEffectArgs {
    pub path: PathBuf,
    /// The first frame of the instance's keyframe.
    #[arg(long)]
    pub at: u32,
    #[arg(long)]
    pub layer: Option<Uuid>,
    /// Which of the keyframe's elements, counted from 0 at the bottom.
    #[arg(long, default_value_t = 0)]
    pub element: usize,
    /// none, brightness, tint, alpha or advanced.
    #[arg(long)]
    pub style: String,
    /// Brightness (-100 to 100), tint (0 to 100) or alpha (0 to 100), in percent.
    #[arg(long, allow_hyphen_values = true)]
    pub amount: Option<f64>,
    /// The tint's color, as #rrggbb.
    #[arg(long, value_parser = color)]
    pub color: Option<Rgba8>,
    /// Advanced: the multipliers in percent (-100 to 100) as red,green,blue,alpha.
    #[arg(long, value_parser = channels, allow_hyphen_values = true)]
    pub multiply: Option<[f64; 4]>,
    /// Advanced: the offsets (-255 to 255) as red,green,blue,alpha.
    #[arg(long, value_parser = channels, allow_hyphen_values = true)]
    pub add: Option<[f64; 4]>,
}

pub fn run(args: &ColorEffectArgs) -> Result<Value> {
    let effect = color_effect::effect_from(
        &args.style,
        EffectArgs {
            percent: args.amount,
            color: args.color,
            multiply: args.multiply,
            add: args.add,
        },
    )?;
    let mut session = crate::project::open_session(&args.path)?;
    let (scene, layer) = crate::project::first_scene_layer(&session, args.layer)?;
    let at = SpanRef {
        layer,
        start: args.at,
        element: args.element,
    };
    let changed = match color_effect::set_color_effect(session.document(), scene, at, effect)? {
        Some(commands) => {
            session.apply(commands)?;
            crate::project::commit_session(&session, &args.path)?;
            true
        }
        None => false,
    };
    let now = color_effect::color_effect_at(session.document(), scene, at)
        .ok_or_else(|| anyhow!("the instance at frame {} is gone", args.at))?;
    Ok(json!({
        "frame": args.at,
        "changed": changed,
        "color_effect": color_effect::describe(now),
    }))
}
