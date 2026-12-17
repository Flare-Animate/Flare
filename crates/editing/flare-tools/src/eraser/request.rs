//! The Eraser as a front end with no pointer asks for it: a path of stage points, a size, a tip,
//! a mode or Faucet, turned into the commands a drag makes, so the command line and the MCP
//! server are a few lines each over this.

use flare_commands::Command;
use flare_core::{LayerId, SceneId, ShapeId};
use flare_document::Document;
use flare_input::InputSample;
use glamx::DVec2;

use super::vector::{MAX_LOOP_POINTS, Take, erase_with};
use super::{EraseMode, MAX_ERASER_SIZE, Rub, TipShape, erase_mode, tip_outlines};

/// The width of the tip a Faucet click uses to find the shape under it.
const FAUCET_PROBE: f64 = 2.0;

/// What the Eraser is asked to do.
#[derive(Clone, Debug)]
pub struct EraseRequest {
    pub mode: EraseMode,
    pub tip: TipShape,
    /// Faucet: delete whole the shape under the first point instead of rubbing along the path.
    pub faucet: bool,
    /// The path the tip travels, in stage points; one is a dot.
    pub points: Vec<DVec2>,
    pub size: f64,
    pub frame: u32,
    pub layer: Option<LayerId>,
    /// The shapes selected, for [`EraseMode::SelectedFills`].
    pub selected: Vec<ShapeId>,
}

/// Why a request makes no change.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum EraseError {
    #[error("the points must be numbers, at least one and at most {MAX_LOOP_POINTS}")]
    BadPoints,
    #[error("the size must be a number from 1 to {MAX_ERASER_SIZE}")]
    BadSize,
    #[error("selected-fills needs at least one shape selected")]
    NothingSelected,
    #[error("nothing is erased there")]
    NothingErased,
}

/// The commands that do what `request` asks, as one undo step. Refuses a request that is
/// malformed or erases nothing, so no empty step is made.
pub fn plan(
    document: &Document,
    scene: SceneId,
    request: &EraseRequest,
) -> Result<Vec<Command>, EraseError> {
    if request.points.is_empty()
        || request.points.len() > MAX_LOOP_POINTS
        || !request.points.iter().all(|p| p.is_finite())
    {
        return Err(EraseError::BadPoints);
    }
    if !(1.0..=MAX_ERASER_SIZE).contains(&request.size) {
        return Err(EraseError::BadSize);
    }
    if request.mode == EraseMode::SelectedFills && request.selected.is_empty() {
        return Err(EraseError::NothingSelected);
    }
    let first = request.points[0];
    let commands = if request.faucet {
        let at = InputSample::mouse(first.x, first.y).ok_or(EraseError::BadPoints)?;
        let probe = tip_outlines(TipShape::Round, &[at], FAUCET_PROBE, false);
        erase_with(
            document,
            scene,
            request.frame,
            &probe,
            Take::Touched,
            request.layer,
        )
    } else {
        let samples: Vec<InputSample> = request
            .points
            .iter()
            .filter_map(|p| InputSample::mouse(p.x, p.y))
            .collect();
        let area = tip_outlines(request.tip, &samples, request.size, false);
        erase_mode(
            document,
            scene,
            request.frame,
            &area,
            request.mode,
            Rub {
                only: request.layer,
                selected: &request.selected,
                start: Some(first),
            },
        )
    };
    if commands.is_empty() {
        return Err(EraseError::NothingErased);
    }
    Ok(commands)
}
