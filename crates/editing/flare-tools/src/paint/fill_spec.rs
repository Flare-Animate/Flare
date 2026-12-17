//! Setting a shape's fill to what a person (or the CLI, or an MCP client) asks for: a solid
//! colour, a gradient of any kind with its stops, or a picture from the library. One function
//! checks the request and makes the commands, so every surface gets the same refusals.

use flare_commands::Command;
use flare_core::{BitmapId, DocumentPoint, Rgba8, SceneId, Transform2D};
use flare_document::{
    BitmapFill, BitmapFillError, Content, Document, Gradient, GradientError, GradientKind,
    GradientStop, Shape, Spread,
};
use glamx::DAffine2;
use thiserror::Error;

use crate::common::{SpanRef, find_element, replace_element};

/// Most pixels a bitmap may have to paint a fill with. The picture is turned into the
/// rasterizer's pixels each time the frame is drawn, so a fill is bounded much tighter than a
/// bitmap in the library (`MAX_BITMAP_PIXELS`, 16 million): 2048 by 2048.
pub const MAX_FILL_BITMAP_PIXELS: u64 = 2048 * 2048;

/// What a shape's fill should be.
#[derive(Debug, Clone, PartialEq)]
pub enum FillSpec {
    Solid(Rgba8),
    Gradient {
        kind: GradientKind,
        from: DocumentPoint,
        to: DocumentPoint,
        spread: Spread,
        stops: Vec<GradientStop>,
    },
    /// A linear gradient laid across the shape's bounds at an angle (0 runs left to right, 90
    /// top to bottom), `length_percent` of the way from corner to corner along that direction
    /// (100 reaches the bounds' edges); the same gradient a pair of points would make.
    AngledGradient {
        degrees: f64,
        length_percent: f64,
        spread: Spread,
        stops: Vec<GradientStop>,
    },
    Bitmap {
        bitmap: BitmapId,
        transform: Transform2D,
        tiled: bool,
        smooth: bool,
    },
}

#[derive(Debug, Error, PartialEq)]
pub enum FillError {
    #[error("the selected element is not a shape")]
    NotAShape,
    #[error("the gradient is not valid: {0}")]
    Gradient(#[from] GradientError),
    #[error("the gradient angle must be a number and its length from 1 to 400 percent")]
    BadAngle,
    #[error("the shape has no area to lay a gradient across")]
    NoBounds,
    #[error("the bitmap fill is not valid: {0}")]
    BitmapFill(#[from] BitmapFillError),
    #[error("the document has no bitmap {0:?}")]
    MissingBitmap(BitmapId),
    #[error("bitmap {name:?} is {pixels} pixels; a fill takes at most {MAX_FILL_BITMAP_PIXELS}")]
    BitmapTooLarge { name: String, pixels: u64 },
}

/// The commands that give the shape at `at` the fill `spec` (one undo step), or `None` when the
/// fill would not change. Nothing is returned for a refused request, so the document is left as it
/// is.
pub fn set_fill(
    document: &Document,
    scene: SceneId,
    at: SpanRef,
    spec: &FillSpec,
) -> Result<Option<Vec<Command>>, FillError> {
    let Some(Content::Shape(shape)) = find_element(document, scene, at) else {
        return Err(FillError::NotAShape);
    };
    let painted = painted_with(document, shape, spec)?;
    if painted == *shape {
        return Ok(None);
    }
    Ok(replace_element(
        document,
        scene,
        at,
        Content::Shape(painted),
    ))
}

/// `shape` as a drawing tool makes it when it is given `spec` for its fill: the same fill
/// [`set_fill`] gives an existing shape, with the refusals it makes, and no document change. A
/// shape drawn with a picture refers to a bitmap the document must hold.
pub fn painted_shape(
    document: &Document,
    shape: &Shape,
    spec: &FillSpec,
) -> Result<Shape, FillError> {
    painted_with(document, shape, spec)
}

fn painted_with(document: &Document, shape: &Shape, spec: &FillSpec) -> Result<Shape, FillError> {
    Ok(match spec {
        FillSpec::Solid(color) => shape.clone().with_fill(*color),
        FillSpec::Gradient {
            kind,
            from,
            to,
            spread,
            stops,
        } => {
            let gradient = Gradient::new(*kind, *from, *to, *spread, stops)?;
            shape.clone().with_gradient(gradient)
        }
        FillSpec::AngledGradient {
            degrees,
            length_percent,
            spread,
            stops,
        } => {
            let bounds = crate::common::shape_bounds(shape).ok_or(FillError::NoBounds)?;
            let (from, to) = angled_points(
                (f64::from(bounds.min.x), f64::from(bounds.min.y)),
                (f64::from(bounds.max.x), f64::from(bounds.max.y)),
                *degrees,
                *length_percent,
            )?;
            let gradient = Gradient::new(GradientKind::Linear, from, to, *spread, stops)?;
            shape.clone().with_gradient(gradient)
        }
        FillSpec::Bitmap {
            bitmap,
            transform,
            tiled,
            smooth,
        } => {
            let picture = document
                .bitmap(*bitmap)
                .ok_or(FillError::MissingBitmap(*bitmap))?;
            let pixels = u64::from(picture.width()) * u64::from(picture.height());
            if pixels > MAX_FILL_BITMAP_PIXELS {
                return Err(FillError::BitmapTooLarge {
                    name: picture.name().to_string(),
                    pixels,
                });
            }
            let fill = BitmapFill::new(*bitmap, *transform, *tiled, *smooth)?;
            shape.clone().with_bitmap_fill(fill)
        }
    })
}

/// A gradient stop as the command lines and the MCP server write it: `OFFSET:#RRGGBB` or
/// `OFFSET:#RRGGBBAA`, the offset from 0 to 1.
pub fn parse_stop(text: &str) -> Result<GradientStop, String> {
    let (offset, color) = text
        .split_once(':')
        .ok_or_else(|| format!("{text:?}: a stop is OFFSET:#RRGGBB, such as 0.5:#ff8000"))?;
    let offset: f64 = offset
        .trim()
        .parse()
        .map_err(|_| format!("{offset:?} is not a number from 0 to 1"))?;
    let color =
        Rgba8::from_hex(color).ok_or_else(|| format!("{color:?} is not a colour like #ff8000"))?;
    GradientStop::new(offset, color).map_err(|e| e.to_string())
}

/// A point as `X,Y` in document units.
pub fn parse_point(text: &str) -> Result<DocumentPoint, String> {
    let (x, y) = parse_pair(text)?;
    DocumentPoint::new(x, y).map_err(|e| format!("{text:?}: {e}"))
}

/// Six numbers, `A,B,C,D,E,F`, of the affine transform that places a picture in the shape.
pub fn parse_matrix(text: &str) -> Result<Transform2D, String> {
    let values: Vec<f64> = text
        .split(',')
        .map(|part| {
            part.trim()
                .parse::<f64>()
                .map_err(|_| format!("{part:?} is not a number"))
        })
        .collect::<Result<_, _>>()?;
    let values = <[f64; 6]>::try_from(values)
        .map_err(|_| format!("{text:?}: give six numbers, a,b,c,d,e,f"))?;
    let [a, b, c, d, e, f] = values;
    let matrix = DAffine2::from_cols_array(&[a, b, c, d, e, f]);
    Transform2D::new(matrix).map_err(|e| format!("{text:?}: {e}"))
}

/// `pad`, `reflect` or `repeat`.
pub fn parse_spread(text: &str) -> Result<Spread, String> {
    match text.trim() {
        "pad" => Ok(Spread::Pad),
        "reflect" => Ok(Spread::Reflect),
        "repeat" => Ok(Spread::Repeat),
        other => Err(format!("unknown spread {other:?}: pad, reflect or repeat")),
    }
}

/// `linear` or `radial`.
pub fn parse_kind(text: &str) -> Result<GradientKind, String> {
    match text.trim() {
        "linear" => Ok(GradientKind::Linear),
        "radial" => Ok(GradientKind::Radial),
        other => Err(format!("unknown gradient {other:?}: linear or radial")),
    }
}

fn parse_pair(text: &str) -> Result<(f64, f64), String> {
    let mut parts = text.split(',');
    let mut next = || -> Result<f64, String> {
        let part = parts
            .next()
            .ok_or_else(|| format!("{text:?}: give two numbers, x,y"))?;
        part.trim()
            .parse::<f64>()
            .map_err(|_| format!("{part:?} is not a number"))
    };
    let pair = (next()?, next()?);
    if parts.next().is_some() {
        return Err(format!("{text:?}: give two numbers, x,y"));
    }
    Ok(pair)
}

#[cfg(test)]
#[path = "fill_spec_tests.rs"]
mod tests;

/// The two points a linear gradient at `degrees` runs between over the box `lo`..`hi`: through its
/// middle, along the direction (0 is left to right, 90 top to bottom), reaching `length_percent`
/// of the distance at which the direction leaves the box's corners (100 touches them).
pub fn angled_points(
    lo: (f64, f64),
    hi: (f64, f64),
    degrees: f64,
    length_percent: f64,
) -> Result<(DocumentPoint, DocumentPoint), FillError> {
    if !degrees.is_finite() || !(1.0..=400.0).contains(&length_percent) {
        return Err(FillError::BadAngle);
    }
    let (w, h) = (hi.0 - lo.0, hi.1 - lo.1);
    if !(w.is_finite() && h.is_finite()) || (w <= 0.0 && h <= 0.0) {
        return Err(FillError::NoBounds);
    }
    let (sin, cos) = degrees.to_radians().sin_cos();
    let half = (cos.abs() * w + sin.abs() * h) / 2.0 * (length_percent / 100.0);
    let (cx, cy) = ((lo.0 + hi.0) / 2.0, (lo.1 + hi.1) / 2.0);
    let point = |sign: f64| DocumentPoint::new(cx + sign * cos * half, cy + sign * sin * half);
    match (point(-1.0), point(1.0)) {
        (Ok(a), Ok(b)) => Ok((a, b)),
        _ => Err(FillError::BadAngle),
    }
}
