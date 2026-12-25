//! A grid point's own handles: given, dragged and taken away, as a bend line point's are.

use flare_commands::Command;
use flare_core::SceneId;
use flare_document::{Deformer, DeformerError, Document, Grid, VertexKind};
use glamx::DVec2;

use super::{DeformerEditError, HandleSide, Target, set_deformer};

/// Point `index` of `grid` made `kind`: auto takes its own handles away, so its neighbours shape
/// it again; any other kind gives it the handles it shows, to drag.
pub(super) fn set_kind(
    document: &Document,
    scene: SceneId,
    target: Target,
    grid: &Grid,
    index: usize,
    kind: VertexKind,
) -> Result<Option<Vec<Command>>, DeformerEditError> {
    let shown = *grid
        .shown_handles()
        .get(index)
        .ok_or(DeformerError::NoSuchPoint(index))?;
    let mut handles = grid.handles();
    handles[index] = match kind {
        VertexKind::Auto => None,
        _ => Some(handles[index].unwrap_or(shown)),
    };
    let posed = grid.clone().with_handles(handles)?;
    set_deformer(document, scene, target, Some(Deformer::Grid(posed)))
}

/// Handle `side` of point `index` of `grid` moved to `to`: the opposite handle turns to stay in
/// line with it, keeping its length, so the grid's line through the point stays smooth.
pub(super) fn move_handle(
    document: &Document,
    scene: SceneId,
    target: Target,
    grid: &Grid,
    index: usize,
    side: HandleSide,
    to: DVec2,
) -> Result<Option<Vec<Command>>, DeformerEditError> {
    let point = *grid
        .points()
        .get(index)
        .ok_or(DeformerError::NoSuchPoint(index))?;
    let mut handles = grid.handles();
    let mut own = handles[index].unwrap_or(grid.shown_handles()[index]);
    let handle = to - point;
    let (moved, opposite) = match side {
        HandleSide::Left => (&mut own.left, &mut own.right),
        HandleSide::Right => (&mut own.right, &mut own.left),
        HandleSide::Up => (&mut own.up, &mut own.down),
        HandleSide::Down => (&mut own.down, &mut own.up),
        HandleSide::In | HandleSide::Out => return Err(DeformerEditError::WrongHandle),
    };
    *moved = handle;
    *opposite = -handle.normalize_or_zero() * opposite.length();
    handles[index] = Some(own);
    let posed = grid.clone().with_handles(handles)?;
    set_deformer(document, scene, target, Some(Deformer::Grid(posed)))
}
