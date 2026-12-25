//! Combine Objects (Modify › Combine Objects): Union, Intersect, Punch and Crop of filled shapes,
//! as Animate's combine has them. The shapes are read as areas, the overlay is done by `i_overlay`
//! (as the Eraser's cut is), and what is made replaces the shapes in their keyframe as one batch
//! and one undo step. The result keeps the paint of the shape it is made from and loses its line:
//! a combined outline is a fill.

#[cfg(test)]
mod tests;

use flare_commands::{Command, apply_all};
use flare_core::SceneId;
use flare_document::{Content, Document, Shape};
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;

use crate::common::cut::{Contour, fill_piece, subpaths};
use crate::common::{SpanRef, find_element, remove_element, replace_element};

/// What combining does to the filled shapes it is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CombineOp {
    /// One shape covering every area, in the top shape's paint.
    Union,
    /// One shape covering the area all of them share, in the top shape's paint.
    Intersect,
    /// The top shape's area is cut out of the shapes under it, and the top shape is removed.
    Punch,
    /// The shapes under the top one keep only what lies inside it, and the top shape is removed.
    Crop,
}

impl CombineOp {
    pub const ALL: [Self; 4] = [Self::Union, Self::Intersect, Self::Punch, Self::Crop];

    /// The name the command line and the MCP server use.
    pub fn key(self) -> &'static str {
        match self {
            Self::Union => "union",
            Self::Intersect => "intersect",
            Self::Punch => "punch",
            Self::Crop => "crop",
        }
    }

    /// The operation a name names, ignoring case.
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|op| op.key().eq_ignore_ascii_case(text.trim()))
    }
}

/// Why the shapes cannot be combined.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CombineError {
    #[error("select at least two shapes to combine")]
    TooFew,
    #[error("the shapes to combine must be on one layer and in one keyframe")]
    NotOneKeyframe,
    #[error("only filled shapes can be combined; a line, a bitmap or a text object cannot")]
    NotFilled,
    #[error("the combined shape would hold no area to draw")]
    Nothing,
}

/// One change to a keyframe's element, by its place in the keyframe.
enum Edit {
    Remove(SpanRef),
    Replace(SpanRef, Shape),
}

/// The batch that combines the shapes `targets` (all in one keyframe) with `op`, as one undo step.
/// The top shape is the one highest in its keyframe.
pub fn combine(
    document: &Document,
    scene: SceneId,
    targets: &[SpanRef],
    op: CombineOp,
) -> Result<Vec<Command>, CombineError> {
    let mut targets = targets.to_vec();
    targets.sort_by_key(|at| at.element);
    targets.dedup();
    if targets.len() < 2 {
        return Err(CombineError::TooFew);
    }
    let first = targets[0];
    if targets
        .iter()
        .any(|at| at.layer != first.layer || at.start != first.start)
    {
        return Err(CombineError::NotOneKeyframe);
    }
    let shapes: Vec<Shape> = targets
        .iter()
        .map(|at| match find_element(document, scene, *at) {
            Some(Content::Shape(shape)) if shape.text().is_none() && !shape.fill_is_invisible() => {
                Ok(shape.clone())
            }
            _ => Err(CombineError::NotFilled),
        })
        .collect::<Result<_, _>>()?;
    let areas: Vec<Vec<Contour>> = shapes
        .iter()
        .map(|shape| {
            subpaths(shape.path())
                .into_iter()
                .map(|(contour, _)| contour)
                .filter(|contour| contour.len() >= 3)
                .collect()
        })
        .collect();
    let edits = plan(op, &targets, &shapes, &areas)?;
    let mut working = document.clone();
    let mut commands = Vec::new();
    // Highest first, so removing an element never moves one still to be edited.
    let mut edits = edits;
    edits.sort_by_key(|edit| std::cmp::Reverse(edit_at(edit).element));
    for edit in edits {
        let step = match edit {
            Edit::Remove(at) => remove_element(&working, scene, at),
            Edit::Replace(at, shape) => replace_element(&working, scene, at, Content::Shape(shape)),
        }
        .ok_or(CombineError::Nothing)?;
        working = apply_all(&working, step.iter().cloned())
            .ok()
            .flatten()
            .ok_or(CombineError::Nothing)?;
        commands.extend(step);
    }
    Ok(commands)
}

fn edit_at(edit: &Edit) -> SpanRef {
    match edit {
        Edit::Remove(at) | Edit::Replace(at, _) => *at,
    }
}

/// The edits each operation makes: the shapes it leaves, replaced or removed.
fn plan(
    op: CombineOp,
    targets: &[SpanRef],
    shapes: &[Shape],
    areas: &[Vec<Contour>],
) -> Result<Vec<Edit>, CombineError> {
    let top_index = targets.len() - 1;
    let top = &targets[top_index];
    let top_shape = &shapes[top_index];
    let top_area = &areas[top_index];
    let mut edits = Vec::new();
    match op {
        CombineOp::Union => {
            let all: Vec<Contour> = areas.iter().flatten().cloned().collect();
            let nothing: Vec<Contour> = Vec::new();
            let joined: Vec<Contour> = all
                .overlay(&nothing, OverlayRule::Subject, FillRule::NonZero)
                .into_iter()
                .flatten()
                .collect();
            let made = piece(top_shape, &joined)?;
            edits.push(Edit::Replace(*top, made));
            for at in &targets[..top_index] {
                edits.push(Edit::Remove(*at));
            }
        }
        CombineOp::Intersect => {
            let mut common = areas[0].clone();
            for other in &areas[1..] {
                common = common
                    .overlay(other, OverlayRule::Intersect, FillRule::NonZero)
                    .into_iter()
                    .flatten()
                    .collect();
            }
            let made = piece(top_shape, &common)?;
            edits.push(Edit::Replace(*top, made));
            for at in &targets[..top_index] {
                edits.push(Edit::Remove(*at));
            }
        }
        CombineOp::Punch | CombineOp::Crop => {
            let rule = if op == CombineOp::Punch {
                OverlayRule::Difference
            } else {
                OverlayRule::Intersect
            };
            for index in 0..top_index {
                let left: Vec<Contour> = areas[index]
                    .overlay(top_area, rule, FillRule::NonZero)
                    .into_iter()
                    .flatten()
                    .collect();
                if left.is_empty() {
                    edits.push(Edit::Remove(targets[index]));
                } else {
                    edits.push(Edit::Replace(targets[index], piece(&shapes[index], &left)?));
                }
            }
            edits.push(Edit::Remove(*top));
        }
    }
    Ok(edits)
}

/// The shape made from `contours` in `like`'s paint; no area left is an error.
fn piece(like: &Shape, contours: &[Contour]) -> Result<Shape, CombineError> {
    if contours.is_empty() {
        return Err(CombineError::Nothing);
    }
    fill_piece(like, contours).ok_or(CombineError::Nothing)
}
