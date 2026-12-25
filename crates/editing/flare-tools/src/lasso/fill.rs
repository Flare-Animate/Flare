//! Lasso Fill: the area a lasso loop encloses, filled with a colour as one new shape on the layer.
//! A freehand loop has as many corners as the stroke has points, so the loop is thinned to the
//! polygon limit before it becomes a shape; the polygon is then drawn by the Polygon tool's own
//! shape builder and placed by the drawing rules every drawing follows.

use flare_commands::Command;
use flare_core::{Rgba8, SceneId};
use flare_document::Document;
use thiserror::Error;

use crate::drawing::{DrawRefusal, Target, draw_shapes};
use crate::polygon::{MAX_CORNERS, PolygonError, polygon_shape};

/// Why the loop could not be filled.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum LassoFillError {
    #[error("the loop encloses no area to fill")]
    NoArea,
    #[error("the loop's points must be numbers")]
    NotFinite,
    #[error("the fill cannot be placed here: {0}")]
    Refused(String),
}

/// The batch that fills the area `loop_points` (stage coordinates, in order) encloses with
/// `fill`, as one new shape at `frame` on `target`.
pub fn fill_loop(
    document: &Document,
    scene: SceneId,
    target: Target,
    frame: u32,
    loop_points: &[(f64, f64)],
    fill: Rgba8,
) -> Result<Vec<Command>, LassoFillError> {
    let step = loop_points.len().div_ceil(MAX_CORNERS).max(1);
    let thinned: Vec<(f64, f64)> = loop_points.iter().step_by(step).copied().collect();
    let shape = polygon_shape(&thinned, fill, None).map_err(|error| match error {
        PolygonError::NotFinite => LassoFillError::NotFinite,
        PolygonError::TooFewCorners | PolygonError::NoArea => LassoFillError::NoArea,
        PolygonError::TooManyCorners => LassoFillError::NoArea,
    })?;
    let plan = draw_shapes(document, scene, target, frame, None, vec![shape], "Layer 1")
        .map_err(|refusal: DrawRefusal| LassoFillError::Refused(refusal.to_string()))?;
    Ok(plan.commands)
}
