//! Variable-width strokes' edits (Animate's Width tool): a profile on a shape's stroke, and its
//! width points. The profile and the math are in `flare_document::width`; this module turns a
//! gesture into the command batch that makes it, so the tool, the command line and the MCP server
//! make the same edit. A batch is one undo step, and a refused one changes nothing.

pub mod saved;
#[cfg(test)]
mod tests;

use flare_commands::Command;
use flare_core::SceneId;
use flare_document::{
    Content, Document, MAX_WIDTH_POINTS, PathSegment, ProfilePreset, Shape, StrokePlace,
    WidthError, WidthPoint, WidthProfile, place_on_stroke, section_at,
};
use glamx::DVec2;

use crate::common::{SpanRef, each_element, find_element, replace_element};

/// Why a width edit is refused.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum WidthToolError {
    #[error("select a shape with a stroke to vary its width")]
    NothingSelected,
    #[error("only a shape with a stroke has a width to vary")]
    NoStroke,
    #[error("there is no such width point on this stroke")]
    NoSuchPoint,
    #[error(transparent)]
    Width(#[from] WidthError),
}

/// One change to a stroke's width points. Factors are of the stroke's nominal half-width (1 is
/// the width set in Properties).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PointEdit {
    /// A point at `t` with these factors; a point already there is replaced.
    Add { t: f32, left: f32, right: f32 },
    /// Point `index` moved to `t` and given these factors; it stays between its neighbours.
    Set {
        index: usize,
        t: f32,
        left: f32,
        right: f32,
    },
    /// Point `index` taken away.
    Remove { index: usize },
}

/// What a stroke's width looks like on the stage, for the tool and for reading: the drawn path,
/// the nominal half-width and the profile (`None` when uniform).
#[derive(Debug, Clone, PartialEq)]
pub struct WidthView {
    /// The outline the stroke is drawn along, as it is drawn (bent by any warp).
    pub path: Vec<PathSegment>,
    /// The nominal half-width.
    pub half: f64,
    pub profile: Option<WidthProfile>,
}

/// A place on a stroke a point is nearest, with the widths there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WidthPlace {
    pub place: StrokePlace,
    /// Half-width factors on the left and right at the place.
    pub left: f32,
    pub right: f32,
    /// The width point at the place, when there is one.
    pub point: Option<usize>,
}

/// The shape at `target` when it is a shape with a stroke.
fn stroked(document: &Document, scene: SceneId, target: SpanRef) -> Result<Shape, WidthToolError> {
    match find_element(document, scene, target) {
        Some(Content::Shape(shape)) if shape.stroke().is_some() => Ok(shape.clone()),
        _ => Err(WidthToolError::NoStroke),
    }
}

/// The batch that gives each of `targets` the profile `profile` (`None`: one width all along).
/// Every target is checked first, so one that is not a stroked shape refuses the whole batch.
pub fn set_profile(
    document: &Document,
    scene: SceneId,
    targets: &[SpanRef],
    profile: Option<WidthProfile>,
) -> Result<Vec<Command>, WidthToolError> {
    if targets.is_empty() {
        return Err(WidthToolError::NothingSelected);
    }
    for target in targets {
        stroked(document, scene, *target)?;
    }
    each_element(document, targets, |doc, target| {
        let shape = stroked(doc, scene, target).ok()?;
        let shape = match &profile {
            Some(profile) => shape.with_width(profile.clone()),
            None => shape.without_width(),
        };
        replace_element(doc, scene, target, Content::Shape(shape))
    })
    .ok_or(WidthToolError::NoStroke)
}

/// The batch that gives every target one of the built-in profiles.
pub fn set_preset(
    document: &Document,
    scene: SceneId,
    targets: &[SpanRef],
    preset: ProfilePreset,
) -> Result<Vec<Command>, WidthToolError> {
    set_profile(document, scene, targets, preset.profile())
}

/// The batch that makes one change to the width points of `target`. It returns the batch and the
/// index of the point the change leaves in place (`None` when it removes one or the stroke ends
/// up uniform).
pub fn edit_point(
    document: &Document,
    scene: SceneId,
    target: SpanRef,
    edit: PointEdit,
) -> Result<(Vec<Command>, Option<usize>), WidthToolError> {
    let shape = stroked(document, scene, target)?;
    let current = shape.width().cloned();
    let (next, index) = match edit {
        PointEdit::Add { t, left, right } => {
            let point = WidthPoint::new(t, left, right).checked()?;
            if let Some(profile) = &current
                && profile.points().len() >= MAX_WIDTH_POINTS
                && profile.index_at(t).is_none()
            {
                return Err(WidthError::TooMany.into());
            }
            let next = match &current {
                Some(profile) => profile.with_point(point),
                None => WidthProfile::new(vec![point]),
            };
            let index = next.as_ref().and_then(|p| p.index_at(t));
            (next, index)
        }
        PointEdit::Set {
            index,
            t,
            left,
            right,
        } => {
            let profile = current.as_ref().ok_or(WidthToolError::NoSuchPoint)?;
            let point = WidthPoint::new(t, left, right).checked()?;
            let next = profile.with_replaced(index, point)?;
            let index = next.as_ref().map(|_| index);
            (next, index)
        }
        PointEdit::Remove { index } => {
            let profile = current.as_ref().ok_or(WidthToolError::NoSuchPoint)?;
            (profile.without(index)?, None)
        }
    };
    let updated = match next {
        Some(profile) => shape.with_width(profile),
        None => shape.without_width(),
    };
    let commands = replace_element(document, scene, target, Content::Shape(updated))
        .ok_or(WidthToolError::NoStroke)?;
    Ok((commands, index))
}

/// The stroke at `target` as it is drawn, with its profile, for the tool to read and for the
/// command line to report. `None` when it has no stroke.
pub fn view(document: &Document, scene: SceneId, target: SpanRef) -> Option<WidthView> {
    let shape = stroked(document, scene, target).ok()?;
    let stroke = shape.stroke()?;
    Some(WidthView {
        path: shape.drawn_path().into_owned(),
        half: stroke.width() / 2.0,
        profile: shape.width().cloned(),
    })
}

/// The place on `target`'s stroke nearest `point` (stage coordinates, which a shape's own are),
/// with its widths there and the width point it is on.
pub fn place(
    document: &Document,
    scene: SceneId,
    target: SpanRef,
    point: DVec2,
) -> Option<WidthPlace> {
    let view = view(document, scene, target)?;
    let place = place_on_stroke(&view.path, point)?;
    let (left, right) = view.profile.as_ref().map_or((1.0, 1.0), |p| p.at(place.t));
    let point = view.profile.as_ref().and_then(|p| p.index_at(place.t));
    Some(WidthPlace {
        place,
        left,
        right,
        point,
    })
}

/// The centre of `target`'s stroke at `t` on subpath `sub`, and the unit normal on its left.
pub fn section(
    document: &Document,
    scene: SceneId,
    target: SpanRef,
    sub: usize,
    t: f32,
) -> Option<(DVec2, DVec2)> {
    let view = view(document, scene, target)?;
    section_at(&view.path, sub, t)
}

/// The shape element `element` of the keyframe on `layer` at `frame`, as a span reference, when
/// it is a stroked shape. The command line and the MCP server name elements this way.
pub fn element_at(
    document: &Document,
    scene: SceneId,
    layer: flare_core::LayerId,
    frame: u32,
    element: usize,
) -> Option<SpanRef> {
    let timeline = crate::common::scene_timeline(document, scene)?;
    let layer = timeline.layers().iter().find(|l| l.id() == layer)?;
    let span = layer.span_at(frame)?;
    let at = SpanRef {
        layer: layer.id(),
        start: span.start(),
        element,
    };
    stroked(document, scene, at).ok().map(|_| at)
}
