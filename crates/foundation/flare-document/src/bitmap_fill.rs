//! Bitmap fills: a shape painted with a picture from the library, placed by a transform in the
//! shape's own coordinates. Tiled, the picture repeats across the shape; otherwise the shape
//! shows the picture's rectangle and nothing else.

use flare_core::{BitmapId, Transform2D};
use thiserror::Error;

/// Smallest magnitude of a bitmap fill's determinant: a transform that squashes the picture onto
/// a line (or a point) paints nothing, so it is refused rather than drawn.
const MIN_DETERMINANT: f64 = 1e-12;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum BitmapFillError {
    #[error("a bitmap fill's transform must not flatten the picture to a line or a point")]
    Singular,
}

/// A library bitmap painting a shape. `transform` maps the picture's pixels (top-left origin,
/// one unit a pixel) into the shape's coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BitmapFill {
    bitmap: BitmapId,
    transform: Transform2D,
    tiled: bool,
    smooth: bool,
}

impl BitmapFill {
    pub fn new(
        bitmap: BitmapId,
        transform: Transform2D,
        tiled: bool,
        smooth: bool,
    ) -> Result<Self, BitmapFillError> {
        if transform.as_affine().matrix2.determinant().abs() < MIN_DETERMINANT {
            return Err(BitmapFillError::Singular);
        }
        Ok(Self {
            bitmap,
            transform,
            tiled,
            smooth,
        })
    }

    /// The library bitmap that paints the shape.
    pub fn bitmap(&self) -> BitmapId {
        self.bitmap
    }

    /// Maps the picture's pixels into the shape's coordinates.
    pub fn transform(&self) -> Transform2D {
        self.transform
    }

    /// Whether the picture repeats across the shape (otherwise it is shown once, in its rectangle).
    pub fn tiled(&self) -> bool {
        self.tiled
    }

    /// Whether the picture is sampled smoothly when it is scaled, or shows its pixels as they are.
    pub fn smooth(&self) -> bool {
        self.smooth
    }
}

#[cfg(test)]
#[path = "bitmap_fill_tests.rs"]
mod tests;
