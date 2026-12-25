//! Asset Warp's edits: placing, dragging and removing the pins of a shape or a bitmap. The
//! deformation itself is in `flare_document::warp`; this module turns a gesture into the command
//! batch that makes it, so the tool, the command line and the MCP server make the same edit.
//!
//! A pin is placed inside its element, or within one element's size of it, and a batch that
//! places a pin further out, names a pin that is not there, or reaches an element that cannot
//! be warped is refused whole. Every batch is one undo step.

#[cfg(test)]
mod tests;

use flare_commands::Command;
use flare_core::{DocumentPoint, SceneId};
use flare_document::{Content, Document, Warp, WarpError};
use glamx::{DAffine2, DVec2};

use crate::common::{
    SpanRef, each_element, find_element, replace_element, scene_timeline, shape_bounds,
};

/// Why a pin edit is refused.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum WarpToolError {
    #[error("select a shape or a bitmap to warp")]
    NothingSelected,
    #[error("only shapes and bitmaps can be warped")]
    NotWarpable,
    #[error("a shape or bitmap to warp has no outline to measure")]
    NoBounds,
    #[error("a pin must sit within one element's size of the element, not at ({x}, {y})")]
    OutsideElement { x: f64, y: f64 },
    #[error(transparent)]
    Warp(#[from] WarpError),
}

/// The element a pin edit works on: its own coordinates, and how they map to the stage.
struct Element {
    /// Maps the element's own coordinates to the stage.
    to_stage: DAffine2,
    min: DVec2,
    max: DVec2,
    warp: Warp,
}

impl Element {
    fn of(document: &Document, content: &Content) -> Result<Self, WarpToolError> {
        match content {
            Content::Shape(shape) => {
                let bounds = shape_bounds(shape).ok_or(WarpToolError::NoBounds)?;
                Ok(Self {
                    to_stage: DAffine2::IDENTITY,
                    min: DVec2::new(f64::from(bounds.min.x), f64::from(bounds.min.y)),
                    max: DVec2::new(f64::from(bounds.max.x), f64::from(bounds.max.y)),
                    warp: shape.warp().cloned().unwrap_or_else(Warp::empty),
                })
            }
            Content::Bitmap(picture) => {
                let size = document
                    .bitmap(picture.bitmap())
                    .ok_or(WarpToolError::NoBounds)?;
                Ok(Self {
                    to_stage: picture.transform().as_affine(),
                    min: DVec2::ZERO,
                    max: DVec2::new(f64::from(size.width()), f64::from(size.height())),
                    warp: picture.warp().cloned().unwrap_or_else(Warp::empty),
                })
            }
            _ => Err(WarpToolError::NotWarpable),
        }
    }

    /// `stage` in the element's own coordinates, when it is within one element's size of the
    /// element (a pin can be dragged a little past the edge to pull a corner).
    fn local(&self, stage: DocumentPoint) -> Result<DocumentPoint, WarpToolError> {
        let inverse = self.to_stage.inverse();
        let p = inverse.transform_point2(stage.as_vec());
        let margin = (self.max - self.min).max_element();
        let inside = p.x >= self.min.x - margin
            && p.x <= self.max.x + margin
            && p.y >= self.min.y - margin
            && p.y <= self.max.y + margin;
        if !inside || !p.is_finite() {
            return Err(WarpToolError::OutsideElement {
                x: stage.as_vec().x,
                y: stage.as_vec().y,
            });
        }
        DocumentPoint::new(p.x, p.y).map_err(|_| WarpToolError::OutsideElement {
            x: stage.as_vec().x,
            y: stage.as_vec().y,
        })
    }

    /// The commands that give the element `at` names the warp `warp`.
    fn with_warp(content: &Content, warp: Warp) -> Option<Content> {
        match content {
            Content::Shape(shape) => Some(Content::Shape(shape.clone().with_warp(warp))),
            Content::Bitmap(picture) => Some(Content::Bitmap(picture.clone().with_warp(warp))),
            _ => None,
        }
    }
}

/// The batch that makes each of `targets` the warp `change` gives it. Every target is checked
/// first, so one that fails refuses the whole batch.
fn edit(
    document: &Document,
    scene: SceneId,
    targets: &[SpanRef],
    change: impl Fn(&Element) -> Result<Warp, WarpToolError>,
) -> Result<Vec<Command>, WarpToolError> {
    if targets.is_empty() {
        return Err(WarpToolError::NothingSelected);
    }
    for target in targets {
        let content = find_element(document, scene, *target).ok_or(WarpToolError::NotWarpable)?;
        change(&Element::of(document, content)?)?;
    }
    each_element(document, targets, |doc, target| {
        let content = find_element(doc, scene, target)?;
        let warp = change(&Element::of(doc, content).ok()?).ok()?;
        let updated = Element::with_warp(content, warp)?;
        replace_element(doc, scene, target, updated)
    })
    .ok_or(WarpToolError::NotWarpable)
}

/// The batch that places a pin where it stands at `at` (stage coordinates) on each target. The
/// pin's rest is `at` itself, so the picture stays as it is until the pin is dragged.
pub fn add_pin(
    document: &Document,
    scene: SceneId,
    targets: &[SpanRef],
    at: DocumentPoint,
) -> Result<Vec<Command>, WarpToolError> {
    edit(document, scene, targets, |element| {
        let rest = element.local(at)?;
        Ok(element.warp.with_pin_added(rest)?)
    })
}

/// The batch that drags pin `index` of each target to `to` (stage coordinates). The pin keeps
/// the place it was placed at.
pub fn move_pin(
    document: &Document,
    scene: SceneId,
    targets: &[SpanRef],
    index: usize,
    to: DocumentPoint,
) -> Result<Vec<Command>, WarpToolError> {
    edit(document, scene, targets, |element| {
        let at = element.local(to)?;
        Ok(element.warp.with_pin_moved(index, at)?)
    })
}

/// The batch that removes pin `index` from each target. An element left with no pins goes back to
/// its own outline and picture.
pub fn remove_pin(
    document: &Document,
    scene: SceneId,
    targets: &[SpanRef],
    index: usize,
) -> Result<Vec<Command>, WarpToolError> {
    edit(document, scene, targets, |element| {
        Ok(element.warp.with_pin_removed(index)?)
    })
}

/// The bottom element of the keyframe of `layer` that holds `frame`, when it is a shape or a
/// bitmap that can be warped. This is what a pin placed with nothing selected goes on.
pub fn element_at(
    document: &Document,
    scene: SceneId,
    layer: flare_core::LayerId,
    frame: u32,
) -> Option<SpanRef> {
    let layer = scene_timeline(document, scene)?
        .layers()
        .iter()
        .find(|l| l.id() == layer)?;
    let span = layer.span_at(frame)?;
    let at = SpanRef {
        layer: layer.id(),
        start: span.start(),
        element: 0,
    };
    matches!(
        find_element(document, scene, at),
        Some(Content::Shape(_) | Content::Bitmap(_))
    )
    .then_some(at)
}

/// The pins of `at`'s element, each with its place on the stage, in the order they were placed.
pub fn stage_pins(document: &Document, scene: SceneId, at: SpanRef) -> Vec<(usize, DVec2)> {
    let Ok(target) = Element::of(
        document,
        match find_element(document, scene, at) {
            Some(content) => content,
            None => return Vec::new(),
        },
    ) else {
        return Vec::new();
    };
    target
        .warp
        .pins()
        .iter()
        .enumerate()
        .map(|(index, pin)| (index, target.to_stage.transform_point2(pin.at().as_vec())))
        .collect()
}

/// The pin of `at`'s element nearest `point` on the stage, within `reach` stage units, if any.
pub fn nearest_pin(
    document: &Document,
    scene: SceneId,
    at: SpanRef,
    point: DocumentPoint,
    reach: f64,
) -> Option<usize> {
    let point = point.as_vec();
    stage_pins(document, scene, at)
        .into_iter()
        .map(|(index, p)| (index, (p - point).length()))
        .filter(|(_, distance)| *distance <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(index, _)| index)
}

/// What a drag on the stage does to the element `at`: the pin under `from` (within `reach`) is
/// dragged to `to`; with no pin there, a new one is placed at `from` and dragged to `to`. The
/// batch is one undo step, and the pin it moves is returned with it, so a Delete can take it away.
pub fn drag_pin(
    document: &Document,
    scene: SceneId,
    at: SpanRef,
    from: DocumentPoint,
    to: DocumentPoint,
    reach: f64,
) -> Result<(Vec<Command>, usize), WarpToolError> {
    if let Some(index) = nearest_pin(document, scene, at, from, reach) {
        return Ok((move_pin(document, scene, &[at], index, to)?, index));
    }
    let index = stage_pins(document, scene, at).len();
    let placed = add_pin(document, scene, &[at], from)?;
    if from == to {
        return Ok((placed, index));
    }
    let working = flare_commands::apply_all(document, placed.iter().cloned())
        .map_err(|_| WarpToolError::NotWarpable)?
        .ok_or(WarpToolError::NotWarpable)?;
    let moved = move_pin(&working, scene, &[at], index, to)?;
    Ok((placed.into_iter().chain(moved).collect(), index))
}
