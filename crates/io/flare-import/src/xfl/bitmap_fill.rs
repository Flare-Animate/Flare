//! Bitmap fills of XFL drawn shapes: a `<BitmapFill>` that names a library bitmap by its item
//! name and places it by a matrix. The matrix is SWF's, which scales a bitmap pixel by 20 (twips),
//! with its translation in pixels, so the linear part is the matrix over 20 and the translation
//! is as written. `original/` reads and writes it the same way (`mm_bitmap.rs`, `read_fill`), and
//! a bitmap pixel maps to the drawing at `(a u + c v) / 20 + tx`, `(b u + d v) / 20 + ty`, which is
//! the placement `flare_render` paints. A fill that does not clip to its shape repeats (tiled).
//! Smoothing is on, Animate's default for a library item (its `allowSmoothing` is not read yet).

use super::Importer;
use super::Severity;
use crate::xml::Node;
use flare_core::{BitmapId, Rgba8, Transform2D};
use glamx::DAffine2;

/// A bitmap fill as read: the library picture, its placement and whether it repeats.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BitmapFillSpec {
    pub(crate) bitmap: BitmapId,
    pub(crate) transform: Transform2D,
    pub(crate) tiled: bool,
}

/// The flat colour a picture fill keeps where the picture cannot be drawn (a grey, not a
/// measured average of the picture).
pub(crate) const PICTURE_FLAT: Rgba8 = Rgba8::opaque(128, 128, 128);

impl Importer {
    /// The bitmap fill a `FillStyle` holds, when its picture is an imported library bitmap. A
    /// fill naming no picture (or none that was imported) gives `None`, and the caller reports it
    /// as not imported.
    pub(super) fn bitmap_fill(&mut self, style: &Node, place: &str) -> Option<BitmapFillSpec> {
        let fill = style.child("BitmapFill")?;
        let path = fill.attr("bitmapPath")?;
        let Some(&bitmap) = self.bitmaps.get(path) else {
            self.note(
                Severity::Unsupported,
                place,
                format!("a bitmap fill names {path:?}, which is not an imported library bitmap"),
            );
            return None;
        };
        let matrix = fill.child("matrix").and_then(|m| m.child("Matrix"));
        let get = |key: &str, default: f64| {
            matrix.and_then(|m| m.attr(key)).map_or(Some(default), |v| {
                v.parse::<f64>().ok().filter(|n| n.is_finite())
            })
        };
        let (a, b, c, d) = (get("a", 20.0), get("b", 0.0), get("c", 0.0), get("d", 20.0));
        let (tx, ty) = (get("tx", 0.0), get("ty", 0.0));
        let (Some(a), Some(b), Some(c), Some(d), Some(tx), Some(ty)) = (a, b, c, d, tx, ty) else {
            self.note(
                Severity::Unsupported,
                place,
                "a bitmap fill's matrix has a number that is not finite; the fill is not imported",
            );
            return None;
        };
        let affine = DAffine2::from_cols_array(&[a / 20.0, b / 20.0, c / 20.0, d / 20.0, tx, ty]);
        let Ok(transform) = Transform2D::new(affine) else {
            self.note(
                Severity::Unsupported,
                place,
                "a bitmap fill's matrix is not invertible; the fill is not imported",
            );
            return None;
        };
        Some(BitmapFillSpec {
            bitmap,
            transform,
            tiled: fill.attr("bitmapIsClipped") != Some("true"),
        })
    }
}
