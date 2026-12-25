//! Parameters of the Eraser.

use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct Erase {
    /// Points [x, y] on the stage of the first scene: the path the tip travels (one is a dot).
    pub points: Vec<[f64; 2]>,
    /// `normal` (the default), `fills`, `lines`, `selected-fills` (needs `selected`) or `inside`
    /// (only the fill under the first point).
    pub mode: Option<String>,
    /// `round` (the default) or `square`.
    pub shape: Option<String>,
    /// Faucet: delete whole the shape under the first point.
    pub faucet: Option<bool>,
    /// Tip width in stage units, 1 to 400; defaults to 20.
    pub size: Option<f64>,
    /// Frame; defaults to 0.
    pub frame: Option<u32>,
    /// Only the shapes on this layer or folder (its id); without it, every shown, unlocked layer.
    pub layer: Option<String>,
    /// Shape ids whose fills `selected-fills` takes.
    pub selected: Option<Vec<String>>,
    /// Fail unless the project is at this revision (from get_info).
    pub expected_revision: Option<u64>,
}
