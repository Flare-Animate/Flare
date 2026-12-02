//! `flare rate`: a validated rational frame rate and one frame boundary.

use anyhow::Result;
use clap::Args;
use flare_core::FrameRate;
use serde_json::{Value, json};

/// Inspect a validated rational frame rate and one zero-based frame boundary.
#[derive(Args)]
pub struct RateArgs {
    numerator: u32,
    denominator: u32,
    #[arg(long, default_value_t = 0)]
    frame: u64,
}

pub fn run(args: RateArgs) -> Result<Value> {
    let rate = FrameRate::new(args.numerator, args.denominator)?;
    Ok(json!({
        "rate": rate,
        "zero_based_frame": args.frame,
        "frame_start_nanoseconds_floor": rate.frame_start_ns(args.frame)?
    }))
}
