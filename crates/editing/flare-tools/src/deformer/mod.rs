//! Putting a deformer on, posing it and taking it off: a grid or a bend line that bends vector
//! artwork for squash and stretch or a rubber hose arm (see `flare_document::deform`).
//!
//! A deformer goes on an instance, where it bends the symbol's artwork and follows the instance
//! wherever it moves, or on a keyframe, where it bends everything the keyframe holds together, a
//! character of many parts included. Each keyframe keeps its own pose and a tween goes from one
//! to the next point by point. Every surface goes through these functions.

use flare_commands::Command;
use flare_core::SceneId;
use flare_document::{Bend, Content, Deformer, DeformerError, Document, Grid};
use glamx::DVec2;
use thiserror::Error;

use crate::common::*;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum DeformerEditError {
    #[error("no element at frame {0}")]
    NoSuchElement(u32),
    #[error(
        "the element at frame {0} is not a symbol instance: put the deformer on the keyframe, or convert it to a symbol"
    )]
    NotAnInstance(u32),
    #[error("no keyframe at frame {0}")]
    NoSuchKeyframe(u32),
    #[error("there is nothing to bend: the artwork has no size")]
    NoArtwork,
    #[error("there is no deformer there")]
    NoDeformer,
    #[error(
        "a bend line runs along the artwork: give it a direction of horizontal, vertical or auto, not {0:?}"
    )]
    BadDirection(String),
    #[error("that preset is for the other kind of deformer")]
    WrongPreset,
    #[error("only a bend line's points have kinds and handles")]
    NotABendLine,
    #[error("a bend line point's handles are in and out; a grid point's left, right, up and down")]
    WrongHandle,
    #[error(transparent)]
    Invalid(#[from] DeformerError),
}

/// What a deformer bends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// The instance `at` names: its symbol's artwork, in the symbol's space.
    Instance(SpanRef),
    /// The keyframe `at` names (its element is ignored): everything it holds, in the layer's
    /// space.
    Keyframe(SpanRef),
}

/// Which way a new bend line runs through the artwork.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Direction {
    /// Along the artwork's longer side: an arm lying flat runs across, one hanging down runs
    /// down.
    #[default]
    Auto,
    Horizontal,
    Vertical,
}

impl Direction {
    /// The direction a command line or a protocol names.
    ///
    /// # Errors
    /// A name that is not `auto`, `horizontal` or `vertical`.
    pub fn from_name(name: &str) -> Result<Self, DeformerEditError> {
        match name {
            "auto" => Ok(Self::Auto),
            "horizontal" => Ok(Self::Horizontal),
            "vertical" => Ok(Self::Vertical),
            other => Err(DeformerEditError::BadDirection(other.to_owned())),
        }
    }
}

fn span_of(
    document: &Document,
    scene: SceneId,
    at: SpanRef,
) -> Result<&flare_document::FrameSpan, DeformerEditError> {
    find_span(document, scene, SpanRef { element: 0, ..at })
        .ok_or(DeformerEditError::NoSuchKeyframe(at.start))
}

fn instance_of(
    document: &Document,
    scene: SceneId,
    at: SpanRef,
) -> Result<&flare_document::Instance, DeformerEditError> {
    let span = find_span(document, scene, at).ok_or(DeformerEditError::NoSuchElement(at.start))?;
    match span.element(at.element) {
        Some(Content::Instance(instance)) => Ok(instance),
        Some(_) => Err(DeformerEditError::NotAnInstance(at.start)),
        None => Err(DeformerEditError::NoSuchElement(at.start)),
    }
}

/// The deformer on `target`, if it has one.
///
/// # Errors
/// No such instance or keyframe.
pub fn deformer_at(
    document: &Document,
    scene: SceneId,
    target: Target,
) -> Result<Option<Deformer>, DeformerEditError> {
    Ok(match target {
        Target::Instance(at) => instance_of(document, scene, at)?.deformer().cloned(),
        Target::Keyframe(at) => span_of(document, scene, at)?.deformer().cloned(),
    })
}

/// The commands that give `target` the deformer `deformer` (`None` takes it off), keeping
/// everything else about it: one undo step. `Ok(None)` when it already has that one.
///
/// # Errors
/// No such instance or keyframe.
pub fn set_deformer(
    document: &Document,
    scene: SceneId,
    target: Target,
    deformer: Option<Deformer>,
) -> Result<Option<Vec<Command>>, DeformerEditError> {
    if deformer_at(document, scene, target)? == deformer {
        return Ok(None);
    }
    match target {
        Target::Instance(at) => {
            let changed = instance_of(document, scene, at)?
                .clone()
                .with_deformer(deformer);
            replace_element(document, scene, at, Content::Instance(changed))
                .map(Some)
                .ok_or(DeformerEditError::NoSuchElement(at.start))
        }
        Target::Keyframe(at) => {
            let span = span_of(document, scene, at)?
                .clone()
                .with_deformer(deformer);
            Ok(Some(replace_span(
                scene,
                SpanRef { element: 0, ..at },
                span,
            )))
        }
    }
}

/// The rest area a new deformer on `target` covers: its artwork's box, in the space it works in.
///
/// # Errors
/// No such instance or keyframe, or artwork with no size.
pub fn artwork_area(
    document: &Document,
    scene: SceneId,
    target: Target,
) -> Result<(DVec2, DVec2), DeformerEditError> {
    let rect = match target {
        Target::Instance(at) => symbol_bounds(document, instance_of(document, scene, at)?.symbol()),
        Target::Keyframe(at) => span_of(document, scene, at)?
            .elements()
            .filter_map(|element| content_bounds(document, element))
            .reduce(|a, b| a.union(b)),
    }
    .ok_or(DeformerEditError::NoArtwork)?;
    let (min, size) = (
        DVec2::new(f64::from(rect.min.x), f64::from(rect.min.y)),
        DVec2::new(f64::from(rect.width()), f64::from(rect.height())),
    );
    if !(size.x > 1e-6 && size.y > 1e-6) {
        return Err(DeformerEditError::NoArtwork);
    }
    Ok((min, size))
}

/// A grid of `columns` by `rows` at rest over `target`'s artwork.
///
/// # Errors
/// As [`artwork_area`], or a count out of range.
pub fn new_grid(
    document: &Document,
    scene: SceneId,
    target: Target,
    columns: usize,
    rows: usize,
) -> Result<Deformer, DeformerEditError> {
    let (min, size) = artwork_area(document, scene, target)?;
    Ok(Deformer::Grid(Grid::new(min, size, columns, rows)?))
}

/// A straight bend line of `points` at rest through the middle of `target`'s artwork, end to
/// end, running `direction`.
///
/// # Errors
/// As [`artwork_area`], or a count out of range.
pub fn new_bend(
    document: &Document,
    scene: SceneId,
    target: Target,
    points: usize,
    direction: Direction,
) -> Result<Deformer, DeformerEditError> {
    let (min, size) = artwork_area(document, scene, target)?;
    let middle = min + size / 2.0;
    let across = match direction {
        Direction::Horizontal => true,
        Direction::Vertical => false,
        Direction::Auto => size.x >= size.y,
    };
    let (from, to) = if across {
        (
            DVec2::new(min.x, middle.y),
            DVec2::new(min.x + size.x, middle.y),
        )
    } else {
        (
            DVec2::new(middle.x, min.y),
            DVec2::new(middle.x, min.y + size.y),
        )
    };
    Ok(Deformer::Bend(Bend::straight(from, to, points)?))
}

/// The commands that move point `index` of `target`'s deformer to `to`, in the space it works
/// in: one undo step.
///
/// # Errors
/// No such instance or keyframe, no deformer on it, no such point or a position out of range.
pub fn move_point(
    document: &Document,
    scene: SceneId,
    target: Target,
    index: usize,
    to: DVec2,
) -> Result<Option<Vec<Command>>, DeformerEditError> {
    let deformer = deformer_at(document, scene, target)?.ok_or(DeformerEditError::NoDeformer)?;
    set_deformer(document, scene, target, Some(deformer.moved(index, to)?))
}

/// A deformer for a command line or a protocol to print: its kind, its size and its points at
/// rest and posed.
pub fn describe(deformer: Option<&Deformer>) -> serde_json::Value {
    use serde_json::json;
    let pairs = |points: &[DVec2]| points.iter().map(|p| [p.x, p.y]).collect::<Vec<_>>();
    match deformer {
        None => json!(null),
        Some(Deformer::Grid(grid)) => json!({
            "kind": "grid",
            "columns": grid.columns(),
            "rows": grid.rows(),
            "rest": pairs(&grid.rest_points()),
            "points": pairs(grid.points()),
        }),
        Some(Deformer::Bend(bend)) => json!({
            "kind": "bend",
            "rest": pairs(bend.rest()),
            "points": pairs(bend.points()),
            "vertices": bend.vertices().iter().map(|v| json!({
                "kind": format!("{:?}", v.kind).to_lowercase(),
                "in": [v.handle_in.x, v.handle_in.y],
                "out": [v.handle_out.x, v.handle_out.y],
            })).collect::<Vec<_>>(),
        }),
    }
}

mod presets;
pub use presets::{
    HandleSide, Preset, apply_preset, handle_side_named, move_handle, set_vertex_kind,
    vertex_kind_named,
};

mod grid_handles;

#[cfg(test)]
mod grid_handles_tests;
#[cfg(test)]
mod tests;
