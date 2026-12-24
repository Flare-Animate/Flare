//! Envelope and Distort: Modify > Transform bends the selected shapes by a mesh of handles (an
//! envelope: four corners, the two tangents of each side, and the inside that follows them) or a
//! frame of four corners (a distortion). The bend is baked into the outlines by
//! `flare_document::envelope`, so the shapes stay ordinary paths and a save needs nothing new.
//!
//! A [`Session`] is opened on the selected shapes and keeps their outlines as they were, so every
//! handle move bends them afresh from there: a drag never compounds its approximation, and each
//! release is one batch that is one undo step. The command line and MCP server open a session,
//! move one handle and commit it in one call. Gradient and picture fills follow a distortion only
//! while its frame is a parallelogram (a matrix can carry them exactly); otherwise they stay where
//! they were, and [`Bent::fills_kept`] counts them so the caller can say so.

#[cfg(test)]
mod tests;

use flare_commands::Command;
use flare_core::{DocumentPoint, SceneId, Transform2D};
use flare_document::envelope::{
    self, Bounds, Mesh, bend_path, distort_moved, frame_of, outline_bounds, quad_affine, quad_mesh,
    rest_mesh,
};
use flare_document::{BitmapFill, Content, Document, Gradient, PathSegment, Shape};
use glamx::{DAffine2, DVec2};

use crate::common::{SpanRef, each_element_with, find_element};

/// How far, in document units, a bent outline may stray from the true curve.
pub const TOLERANCE: f64 = 0.05;

/// Why an envelope or distortion is refused. Nothing is changed when it is.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum BendError {
    #[error("select the shapes or drawing objects to bend")]
    NothingSelected,
    #[error(
        "only shapes and drawing objects can be bent: break symbols, bitmaps and groups apart first"
    )]
    NotBendable,
    #[error("a shape with an Asset Warp cannot be bent: remove its pins first")]
    Warped,
    #[error("the selection has no outline to bend")]
    NoOutline,
    #[error("a shape is no longer where the bend began: start again")]
    Gone,
    #[error("there is no handle {0}: an envelope has 0 to 15, a distortion 0 to 7")]
    NoSuchHandle(usize),
    #[error("the bent outline would be too large to draw; move the handles back a little")]
    TooLarge,
}

/// What the handles are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The corners, the tangents of each side and the inside (Envelope).
    Envelope,
    /// Four corners only; the sides stay straight (Distort).
    Distort,
}

/// The result of a bend: the commands that make it, and how many shapes' fills stayed where they
/// were because the bend was not a matrix they could follow.
#[derive(Debug, Clone, PartialEq)]
pub struct Bent {
    pub commands: Vec<Command>,
    pub fills_kept: usize,
}

/// An open envelope or distortion: the shapes it bends, as they were when it opened, and the
/// rectangle and mesh they are bent by at rest.
#[derive(Debug, Clone, PartialEq)]
pub struct Session {
    kind: Kind,
    rest: Bounds,
    originals: Vec<(SpanRef, Shape)>,
}

impl Session {
    /// Opens a session on the shapes `targets` name, in the keyframes they are in. Every target
    /// must be a shape without an Asset Warp, and each must have an outline.
    ///
    /// # Errors
    /// [`BendError`] when there is nothing to bend, something that cannot be bent, or no outline.
    pub fn open(
        document: &Document,
        scene: SceneId,
        targets: &[SpanRef],
        kind: Kind,
    ) -> Result<Self, BendError> {
        if targets.is_empty() {
            return Err(BendError::NothingSelected);
        }
        let mut originals = Vec::with_capacity(targets.len());
        let mut outline: Option<Bounds> = None;
        for at in targets {
            let Some(Content::Shape(shape)) = find_element(document, scene, *at) else {
                return Err(BendError::NotBendable);
            };
            if shape.warp().is_some() {
                return Err(BendError::Warped);
            }
            let here = outline_bounds(shape.path()).ok_or(BendError::NoOutline)?;
            outline = Some(match outline {
                None => here,
                Some(b) => Bounds::new(b.min.min(here.min), b.max.max(here.max)),
            });
            originals.push((*at, shape.clone()));
        }
        let rest = outline.ok_or(BendError::NoOutline)?.padded();
        if !rest.min.is_finite() || !rest.max.is_finite() {
            return Err(BendError::NoOutline);
        }
        Ok(Self {
            kind,
            rest,
            originals,
        })
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// The rectangle the mesh is laid over, in the keyframes' space.
    pub fn rest(&self) -> Bounds {
        self.rest
    }

    /// The mesh that leaves the shapes as they were.
    pub fn rest_mesh(&self) -> Mesh {
        rest_mesh(&self.rest)
    }

    /// The shapes the session bends, with where each one is.
    pub fn targets(&self) -> Vec<SpanRef> {
        self.originals.iter().map(|(at, _)| *at).collect()
    }

    /// The shapes as they were when the session opened, in the order of [`Session::targets`].
    pub fn originals(&self) -> impl Iterator<Item = &Shape> {
        self.originals.iter().map(|(_, shape)| shape)
    }

    /// The commands that bend the session's shapes by `mesh` (a distortion's mesh is its frame's
    /// bilinear surface; see [`distort_mesh`]). Every shape is checked first: one that cannot be
    /// bent refuses the whole.
    ///
    /// # Errors
    /// [`BendError::Gone`] when a shape is no longer in its keyframe, [`BendError::TooLarge`]
    /// when a bent outline would be past the document's limit.
    pub fn bend(
        &self,
        document: &Document,
        scene: SceneId,
        mesh: &Mesh,
    ) -> Result<Bent, BendError> {
        let carry = match self.kind {
            Kind::Distort => quad_affine(&self.rest, &envelope::corners(mesh), 0.01),
            Kind::Envelope => None,
        };
        let targets = self.targets();
        let found = each_element_with(document, &targets, |doc, at| {
            let original = self.original(at)?;
            let Some(Content::Shape(_)) = find_element(doc, scene, at) else {
                return None;
            };
            let (shape, kept) = bent_shape(original, mesh, &self.rest, carry.as_ref())?;
            let commands = crate::common::replace_element(doc, scene, at, Content::Shape(shape))?;
            Some((commands, usize::from(kept)))
        });
        match found {
            Some((commands, kept)) => Ok(Bent {
                commands,
                fills_kept: kept.into_iter().sum(),
            }),
            None => Err(self.explain(document, scene)),
        }
    }

    fn original(&self, at: SpanRef) -> Option<&Shape> {
        self.originals
            .iter()
            .find(|(target, _)| *target == at)
            .map(|(_, shape)| shape)
    }

    /// Why no command came out of [`Session::bend`]: a missing shape, or one too large.
    fn explain(&self, document: &Document, scene: SceneId) -> BendError {
        let gone = self
            .originals
            .iter()
            .any(|(at, _)| !matches!(find_element(document, scene, *at), Some(Content::Shape(_))));
        if gone {
            BendError::Gone
        } else {
            BendError::TooLarge
        }
    }
}

/// The envelope mesh with control point `index` moved to `to`, the inside following a boundary
/// handle as a Coons patch does, and its tangents taking a corner along.
///
/// # Errors
/// [`BendError::NoSuchHandle`] for an index past 15.
pub fn envelope_mesh(current: &Mesh, index: usize, to: DVec2) -> Result<Mesh, BendError> {
    let start = current
        .get(index)
        .copied()
        .ok_or(BendError::NoSuchHandle(index))?;
    Ok(envelope::moved(current, index, to - start))
}

/// The distortion frame with corner `index` (0 to 3) taken to `to`, or with a side (4 to 7) moved
/// to `to` by its own displacement. With `taper`, a corner's neighbour moves the other way too
/// (see [`envelope::distort_moved`]).
///
/// # Errors
/// [`BendError::NoSuchHandle`] for an index past 7.
pub fn distort_frame(
    current: &[DVec2; 4],
    index: usize,
    to: DVec2,
    taper: bool,
) -> Result<[DVec2; 4], BendError> {
    if index >= 8 {
        return Err(BendError::NoSuchHandle(index));
    }
    let start = envelope::distort_handle(current, index);
    Ok(distort_moved(current, index, to - start, taper))
}

/// The mesh of a distortion with the given frame (clockwise from the top-left).
pub fn distort_mesh(frame: &[DVec2; 4]) -> Mesh {
    quad_mesh(frame)
}

/// The frame a session starts with: its rest rectangle's corners.
pub fn rest_frame(session: &Session) -> [DVec2; 4] {
    frame_of(&session.rest())
}

/// `original` bent by `mesh`, with the fills it carries, and whether a fill had to stay where it
/// was. `carry` is the matrix a distortion is, when it is one: gradients and pictures follow it.
fn bent_shape(
    original: &Shape,
    mesh: &Mesh,
    rest: &Bounds,
    carry: Option<&DAffine2>,
) -> Option<(Shape, bool)> {
    let path: Vec<PathSegment> = bend_path(original.path(), mesh, rest, TOLERANCE)?;
    let shape = Shape::new(original.id(), path, original.fill())
        .ok()?
        .painted_like(original);
    let placed = original.gradient().is_some() || original.bitmap_fill().is_some();
    match carry {
        Some(matrix) => Some((carried(shape, original, matrix)?, false)),
        None => Some((shape, placed)),
    }
}

/// `shape` (bent) with the fills of `original` carried by `matrix`: a gradient's points and a
/// picture's transform are mapped, as a rigid or affine move maps them.
fn carried(mut shape: Shape, original: &Shape, matrix: &DAffine2) -> Option<Shape> {
    let map = |p: DocumentPoint| {
        let q = matrix.transform_point2(p.as_vec());
        DocumentPoint::new(q.x, q.y).ok()
    };
    if let Some(g) = original.gradient() {
        let mapped = Gradient::new(
            g.kind(),
            map(g.from())?,
            map(g.to())?,
            g.spread(),
            g.stops(),
        )
        .ok()?;
        shape = shape.with_gradient(mapped);
    }
    if let Some(fill) = original.bitmap_fill() {
        let transform = Transform2D::new(*matrix * fill.transform().as_affine()).ok()?;
        let moved = BitmapFill::new(fill.bitmap(), transform, fill.tiled(), fill.smooth()).ok()?;
        shape = shape.with_bitmap_fill(moved);
    }
    Some(shape)
}
