//! Ready-made poses for a deformer, and a bend line's points made corners, smooth or cusps with
//! handles to drag.

use flare_commands::Command;
use flare_core::SceneId;
use flare_document::{BendPreset, BendVertex, Deformer, Document, GridPreset, VertexKind};
use glamx::DVec2;

use super::{DeformerEditError, Target, deformer_at, set_deformer};

/// A ready-made pose, for a grid or for a bend line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    Grid(GridPreset),
    Bend(BendPreset),
}

/// One of a deformer point's handles: a bend line point's two, or a grid point's four.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandleSide {
    /// A bend line point's, toward the point before.
    In,
    /// A bend line point's, toward the point after.
    Out,
    /// A grid point's, toward its neighbour on that side.
    Left,
    Right,
    Up,
    Down,
}

impl Preset {
    /// The preset a command line or a protocol names: squash, stretch, lean-left, lean-right,
    /// bulge or pinch for a grid; straight, c, reversed-c, s or z for a bend line.
    ///
    /// # Errors
    /// Any other name, as a message listing them.
    pub fn from_name(name: &str) -> Result<Self, String> {
        Ok(match name {
            "squash" => Self::Grid(GridPreset::Squash),
            "stretch" => Self::Grid(GridPreset::Stretch),
            "lean-left" => Self::Grid(GridPreset::LeanLeft),
            "lean-right" => Self::Grid(GridPreset::LeanRight),
            "bulge" => Self::Grid(GridPreset::Bulge),
            "pinch" => Self::Grid(GridPreset::Pinch),
            "straight" => Self::Bend(BendPreset::Straight),
            "c" => Self::Bend(BendPreset::C),
            "reversed-c" => Self::Bend(BendPreset::ReversedC),
            "s" => Self::Bend(BendPreset::S),
            "z" => Self::Bend(BendPreset::Z),
            other => {
                return Err(format!(
                    "a preset is squash, stretch, lean-left, lean-right, bulge or pinch (a grid), or straight, c, reversed-c, s or z (a bend line), not {other:?}"
                ));
            }
        })
    }
}

/// The kind of bend line point a command line or a protocol names: auto, corner, smooth or cusp.
///
/// # Errors
/// Any other name.
pub fn vertex_kind_named(name: &str) -> Result<VertexKind, String> {
    match name {
        "auto" => Ok(VertexKind::Auto),
        "corner" => Ok(VertexKind::Corner),
        "smooth" => Ok(VertexKind::Smooth),
        "cusp" => Ok(VertexKind::Cusp),
        other => Err(format!(
            "a point's kind is auto, corner, smooth or cusp, not {other:?}"
        )),
    }
}

/// The handle a command line or a protocol names: in or out on a bend line, left, right, up or
/// down on a grid.
///
/// # Errors
/// Any other name.
pub fn handle_side_named(name: &str) -> Result<HandleSide, String> {
    match name {
        "in" => Ok(HandleSide::In),
        "out" => Ok(HandleSide::Out),
        "left" => Ok(HandleSide::Left),
        "right" => Ok(HandleSide::Right),
        "up" => Ok(HandleSide::Up),
        "down" => Ok(HandleSide::Down),
        other => Err(format!(
            "a handle is in or out (a bend line), or left, right, up or down (a grid), not {other:?}"
        )),
    }
}

/// The commands that pose `target`'s deformer as `preset` says, from its rest pose: one undo
/// step, `Ok(None)` when it is posed so already.
///
/// # Errors
/// No such target, no deformer on it, or a preset for the other kind of deformer.
pub fn apply_preset(
    document: &Document,
    scene: SceneId,
    target: Target,
    preset: Preset,
) -> Result<Option<Vec<Command>>, DeformerEditError> {
    let deformer = deformer_at(document, scene, target)?.ok_or(DeformerEditError::NoDeformer)?;
    let posed = match (&deformer, preset) {
        (Deformer::Grid(grid), Preset::Grid(preset)) => Deformer::Grid(preset.apply(grid)?),
        (Deformer::Bend(bend), Preset::Bend(preset)) => Deformer::Bend(preset.apply(bend)?),
        _ => return Err(DeformerEditError::WrongPreset),
    };
    set_deformer(document, scene, target, Some(posed))
}

/// The commands that make point `index` of `target`'s bend line pass as `kind`: one undo step.
/// A point given handles starts with the ones the curve already had there, so the line does not
/// jump; a corner has none.
///
/// # Errors
/// No such target, no deformer, not a bend line, or no such point.
pub fn set_vertex_kind(
    document: &Document,
    scene: SceneId,
    target: Target,
    index: usize,
    kind: VertexKind,
) -> Result<Option<Vec<Command>>, DeformerEditError> {
    let bend = match deformer_at(document, scene, target)? {
        Some(Deformer::Bend(bend)) => bend,
        Some(Deformer::Grid(grid)) => {
            return super::grid_handles::set_kind(document, scene, target, &grid, index, kind);
        }
        None => return Err(DeformerEditError::NoDeformer),
    };
    let mut vertices = bend.vertices();
    let point = *bend
        .points()
        .get(index)
        .ok_or(flare_document::DeformerError::NoSuchPoint(index))?;
    let pieces = bend.pieces();
    let shown_in = index
        .checked_sub(1)
        .and_then(|k| pieces.get(k))
        .map_or(DVec2::ZERO, |c| c[2] - point);
    let shown_out = pieces.get(index).map_or(DVec2::ZERO, |c| c[1] - point);
    let vertex = &mut vertices[index];
    *vertex = match kind {
        VertexKind::Auto | VertexKind::Corner => BendVertex::new(kind, DVec2::ZERO, DVec2::ZERO),
        // Keep handles already dragged; a point with none takes the curve's, or else a short
        // pair along the line, so there is something to grab.
        _ if vertex.kind.has_handles() => BendVertex { kind, ..*vertex },
        _ => {
            let along = bend.points().get(index + 1).map_or_else(
                || point - bend.points()[index.saturating_sub(1)],
                |next| *next - point,
            ) / 3.0;
            let (into, out) = if shown_in == DVec2::ZERO && shown_out == DVec2::ZERO {
                (-along, along)
            } else {
                (shown_in, shown_out)
            };
            BendVertex::new(kind, into, out)
        }
    };
    let posed = bend.with_vertices(vertices)?;
    set_deformer(document, scene, target, Some(Deformer::Bend(posed)))
}

/// The commands that move handle `side` of point `index` of `target`'s bend line to `to` (in
/// the space the deformer works in): one undo step. On a smooth point the other handle turns to
/// stay opposite, keeping its length; on a cusp it stays.
///
/// # Errors
/// No such target, no deformer, not a bend line, or no such point.
pub fn move_handle(
    document: &Document,
    scene: SceneId,
    target: Target,
    index: usize,
    side: HandleSide,
    to: DVec2,
) -> Result<Option<Vec<Command>>, DeformerEditError> {
    let bend = match deformer_at(document, scene, target)? {
        Some(Deformer::Bend(bend)) => bend,
        Some(Deformer::Grid(grid)) => {
            return super::grid_handles::move_handle(
                document, scene, target, &grid, index, side, to,
            );
        }
        None => return Err(DeformerEditError::NoDeformer),
    };
    let point = *bend
        .points()
        .get(index)
        .ok_or(flare_document::DeformerError::NoSuchPoint(index))?;
    let mut vertices = bend.vertices();
    let vertex = &mut vertices[index];
    if !vertex.kind.has_handles() {
        return Ok(None);
    }
    let handle = to - point;
    let (moved, other) = match side {
        HandleSide::In => (&mut vertex.handle_in, vertex.handle_out),
        HandleSide::Out => (&mut vertex.handle_out, vertex.handle_in),
        _ => return Err(DeformerEditError::WrongHandle),
    };
    *moved = handle;
    if vertex.kind == VertexKind::Smooth {
        let opposite = -handle.normalize_or_zero() * other.length();
        if side == HandleSide::In {
            vertex.handle_out = opposite;
        } else {
            vertex.handle_in = opposite;
        }
    }
    let posed = bend.with_vertices(vertices)?;
    set_deformer(document, scene, target, Some(Deformer::Bend(posed)))
}
