//! The Rectangle and Oval Primitives without a mouse, and the edits that change one: drawing it
//! from a box, setting its corner radii, angles, inner radius and closing (Properties, the command
//! line and the MCP server), dragging its handles on the stage (`handles`), and Break Apart, which
//! turns it into a plain shape. Each edit is a command batch, so it is one undo step.
//!
//! The model is `flare_document::primitive`: a primitive is live only while its outline is still
//! the one it draws, so an edit here works from the outline's placement and writes the new one.

#[cfg(test)]
mod handle_tests;
mod handles;
#[cfg(test)]
mod tests;

use flare_commands::Command;
use flare_core::{Rgba8, SceneId, ShapeId};
use flare_document::{Content, Document, Primitive, Shape};
use glamx::{DAffine2, DVec2};
use thiserror::Error;

use crate::common::{SpanRef, find_element, replace_element};
use crate::shape_tools::Paint;

pub use handles::{Handle, HandlePlace, drag, handles, preview};

/// The largest number a primitive takes, in document units.
pub const MAX_NUMBER: f64 = flare_document::MAX_PRIMITIVE_SIDE;

/// Why a primitive could not be drawn or changed.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum PrimitiveError {
    #[error("every number must be finite and within +-1,000,000")]
    NotFinite,
    #[error("a primitive needs a width and a height above zero")]
    NoSize,
    #[error("an angle is between 0 and 360 degrees")]
    Angle,
    #[error("the inner radius is between 0 and 99 per cent of the radius")]
    Inner,
    #[error("an open arc has no fill, so it needs a stroke")]
    OpenNeedsStroke,
    #[error("select one Rectangle or Oval Primitive")]
    NothingSelected,
    #[error(
        "that shape is not a Rectangle or Oval Primitive: one whose outline has been reshaped, bent or broken apart is an ordinary shape"
    )]
    NotPrimitive,
    #[error("'{0}' is not an option of this primitive")]
    WrongOption(&'static str),
}

/// The parameters to set; `None` keeps the current value. Sizes and radii are in document units,
/// angles in degrees and `inner` as a share of the radius (0 to 0.99).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Change {
    pub w: Option<f64>,
    pub h: Option<f64>,
    /// A Rectangle's radius for each corner, top-left first, clockwise.
    pub radii: Option<[f64; 4]>,
    pub start: Option<f64>,
    pub end: Option<f64>,
    pub inner: Option<f64>,
    pub closed: Option<bool>,
}

impl Change {
    /// The primitive `self` makes of `old`, checked: an option the kind does not have, or a number
    /// out of range, is refused.
    pub fn applied_to(self, old: Primitive) -> Result<Primitive, PrimitiveError> {
        let side = |v: Option<f64>, keep: f64| match v {
            Some(v) if !v.is_finite() || v.abs() > MAX_NUMBER => Err(PrimitiveError::NotFinite),
            Some(v) if v <= 0.0 => Err(PrimitiveError::NoSize),
            Some(v) => Ok(v),
            None => Ok(keep),
        };
        let angle = |v: Option<f64>, keep: f64| match v {
            Some(v) if !v.is_finite() => Err(PrimitiveError::NotFinite),
            Some(v) if !(0.0..=360.0).contains(&v) => Err(PrimitiveError::Angle),
            Some(v) => Ok(v),
            None => Ok(keep),
        };
        match old {
            Primitive::Rect { w, h, radii } => {
                if self.start.is_some() || self.end.is_some() {
                    return Err(PrimitiveError::WrongOption("start or end"));
                }
                if self.inner.is_some() {
                    return Err(PrimitiveError::WrongOption("inner"));
                }
                if self.closed.is_some() {
                    return Err(PrimitiveError::WrongOption("close"));
                }
                let next = Primitive::Rect {
                    w: side(self.w, w)?,
                    h: side(self.h, h)?,
                    radii: match self.radii {
                        Some(r) if r.iter().any(|v| !v.is_finite() || v.abs() > MAX_NUMBER) => {
                            return Err(PrimitiveError::NotFinite);
                        }
                        Some(r) => r,
                        None => radii,
                    },
                };
                Ok(next.sanitized())
            }
            Primitive::Oval {
                w,
                h,
                start,
                end,
                inner,
                closed,
            } => {
                if self.radii.is_some() {
                    return Err(PrimitiveError::WrongOption("radii"));
                }
                let inner = match self.inner {
                    Some(i) if !i.is_finite() => return Err(PrimitiveError::NotFinite),
                    Some(i) if !(0.0..=flare_document::MAX_PRIMITIVE_INNER).contains(&i) => {
                        return Err(PrimitiveError::Inner);
                    }
                    Some(i) => i,
                    None => inner,
                };
                Ok(Primitive::Oval {
                    w: side(self.w, w)?,
                    h: side(self.h, h)?,
                    start: angle(self.start, start)?,
                    end: angle(self.end, end)?,
                    inner,
                    closed: self.closed.unwrap_or(closed),
                }
                .sanitized())
            }
        }
    }
}

/// `primitive` drawn with its top-left corner of its box at (`x`, `y`), painted as `paint`: a
/// drawing object of its own, as the Rectangle and Oval tools draw. A closed primitive takes its
/// fill; an open arc takes none and needs a stroke.
pub fn draw(primitive: Primitive, x: f64, y: f64, paint: &Paint) -> Result<Shape, PrimitiveError> {
    let (w, h) = primitive.size();
    if ![x, y, w, h]
        .iter()
        .all(|v| v.is_finite() && v.abs() <= MAX_NUMBER)
    {
        return Err(PrimitiveError::NotFinite);
    }
    if w <= 0.0 || h <= 0.0 {
        return Err(PrimitiveError::NoSize);
    }
    let primitive = primitive.sanitized();
    let outline = primitive.outline().ok_or(PrimitiveError::NotFinite)?;
    let centre = DAffine2::from_translation(DVec2::new(x + w / 2.0, y + h / 2.0));
    let path =
        flare_document::primitive::place(&outline, centre).ok_or(PrimitiveError::NotFinite)?;
    let open = primitive.is_open();
    if open && paint.stroke.is_none() {
        return Err(PrimitiveError::OpenNeedsStroke);
    }
    let fill = if open { Rgba8::TRANSPARENT } else { paint.fill };
    let shape = Shape::new(ShapeId::new(), path, fill)
        .map_err(|_| PrimitiveError::NotFinite)?
        .with_primitive(primitive);
    Ok(match paint.stroke {
        Some(stroke) => shape.with_stroke(stroke),
        None => shape,
    })
}

/// The live primitive at `at` and the placement of its outline, when the element is one.
pub fn primitive_at(
    document: &Document,
    scene: SceneId,
    at: SpanRef,
) -> Option<(Primitive, DAffine2)> {
    match find_element(document, scene, at)? {
        Content::Shape(shape) => shape.primitive_frame(),
        _ => None,
    }
}

/// The commands that change the primitive at `at` by `change`: its outline is drawn again from the
/// new parameters, at the placement it had, with the paint and any Asset Warp it had. Changing
/// nothing gives no commands.
pub fn apply(
    document: &Document,
    scene: SceneId,
    at: SpanRef,
    change: Change,
) -> Result<Vec<Command>, PrimitiveError> {
    let Some(Content::Shape(shape)) = find_element(document, scene, at) else {
        return Err(PrimitiveError::NothingSelected);
    };
    let (old, placement) = shape
        .primitive_frame()
        .ok_or(PrimitiveError::NotPrimitive)?;
    let next = change.applied_to(old)?;
    if next == old {
        return Ok(Vec::new());
    }
    let outline = next.outline().ok_or(PrimitiveError::NotFinite)?;
    let path =
        flare_document::primitive::place(&outline, placement).ok_or(PrimitiveError::NotFinite)?;
    let open = next.is_open();
    if open && shape.stroke().is_none() {
        return Err(PrimitiveError::OpenNeedsStroke);
    }
    // An open arc has no fill, as the Oval tool's open arc has none.
    let fill = if open {
        Rgba8::TRANSPARENT
    } else {
        shape.fill()
    };
    let edited = Shape::new(shape.id(), path, fill)
        .map_err(|_| PrimitiveError::NotFinite)?
        .painted_like(shape)
        .with_primitive(next);
    replace_element(document, scene, at, Content::Shape(edited)).ok_or(PrimitiveError::NotPrimitive)
}

/// Break Apart on a primitive: the same outline as an ordinary shape, with no parameters. `None`
/// when the element is not a live primitive.
pub fn break_apart(document: &Document, scene: SceneId, at: SpanRef) -> Option<Vec<Command>> {
    let Some(Content::Shape(shape)) = find_element(document, scene, at) else {
        return None;
    };
    shape.live_primitive()?;
    replace_element(
        document,
        scene,
        at,
        Content::Shape(shape.clone().without_primitive()),
    )
}
