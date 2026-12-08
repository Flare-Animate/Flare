//! Parameters of Move Corner, which moves an end or corner of merged drawing and what is joined
//! to it.

use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct MoveCorner {
    /// Where the corner is taken hold of, [x, y] on the stage of the first scene: the end or
    /// corner of merged drawing nearest it.
    pub from: [f64; 2],
    /// Where the corner goes; every merged line that meets it there goes with it.
    pub to: [f64; 2],
    /// How far from a corner a grab still takes hold of it, in stage units, 0 to 100; defaults to 6.
    pub tolerance: Option<f64>,
    /// Frame; defaults to 0.
    pub frame: Option<u32>,
    /// Only the shapes on this layer (its id); without it, those on every unlocked layer.
    pub layer: Option<String>,
    /// Only say which corner would be taken and what is joined to it; changes nothing and needs
    /// no write access.
    pub dry_run: Option<bool>,
    /// Fail unless the project is at this revision (from get_info).
    pub expected_revision: Option<u64>,
}
