//! Shape hints: the `<morphHintsList>` of a shape tween's first keyframe.
//!
//! Animate writes one `<MorphHint startPoint="x, y" endPoint="x, y" key="0"/>` per hint, in
//! letter order (`a` first). A point is a signed 24.8 fixed-point number of twips, written as
//! `#WHOLE.FRACTION` in hexadecimal, or as a decimal in units of 256 twips. The layout is from
//! Animate's saved files as read by AniCraft's `morph_hints` (MIT OR Apache-2.0) and from
//! JPEXS's writer (the layout only); see docs/FLASH-FORMATS.md. `key` is not read.

use flare_core::DocumentPoint;
use flare_document::{MAX_SHAPE_HINTS, ShapeHint, Tween, hint_letter};

use crate::xml::Node;

use super::*;

/// Twips per pixel.
const TWIPS_PER_PX: f64 = 20.0;

/// Decodes one point of a morph hint into layer pixels, or `None` when it is malformed.
pub(crate) fn parse_point(text: &str) -> Option<DocumentPoint> {
    let mut parts = text
        .split([',', ' '])
        .filter(|part| !part.trim().is_empty());
    let x = twips(parts.next()?)?;
    let y = twips(parts.next()?)?;
    if parts.next().is_some() {
        return None;
    }
    DocumentPoint::new(x / TWIPS_PER_PX, y / TWIPS_PER_PX).ok()
}

/// One coordinate in twips: the hexadecimal form's 32-bit value, or a decimal in units of 256
/// twips.
fn twips(text: &str) -> Option<f64> {
    let text = text.trim();
    let value = match text.strip_prefix('#') {
        Some(hex) => {
            let (whole, frac) = hex.split_once('.').unwrap_or((hex, ""));
            let hexdigits = |d: &str| d.bytes().all(|b| b.is_ascii_hexdigit());
            if !hexdigits(whole)
                || !hexdigits(frac)
                || whole.len() > 8
                || frac.len() > 2
                || (whole.is_empty() && frac.is_empty())
            {
                return None;
            }
            let whole = if whole.is_empty() {
                0
            } else {
                u32::from_str_radix(whole, 16).ok()?
            };
            // A single fraction digit is the high nibble of the byte.
            let frac = match frac.len() {
                0 => 0,
                1 => u32::from_str_radix(frac, 16).ok()? << 4,
                _ => u32::from_str_radix(frac, 16).ok()?,
            };
            f64::from((whole.wrapping_shl(8) | frac) as i32)
        }
        None => text.parse::<f64>().ok()? * 256.0,
    };
    value.is_finite().then_some(value.round())
}

impl Importer {
    /// The shape hints a shape tween starting at `frame` carries, `a` first. Hints steer only,
    /// so a malformed one drops the whole list (letters name positions, and a gap would move
    /// the later ones) and that is reported. A list on a frame that is not a shape tween is
    /// reported too: Animate does not write one there.
    pub(super) fn frame_hints(
        &mut self,
        frame: &Node,
        tween: Tween,
        place: &str,
    ) -> Vec<ShapeHint> {
        // Animate keeps the list inside the frame's MorphShape (the layout written here); a list
        // directly on the frame is read too.
        let list = frame.child("morphHintsList").or_else(|| {
            frame
                .child("MorphShape")
                .and_then(|m| m.child("morphHintsList"))
        });
        let Some(list) = list else {
            return Vec::new();
        };
        let nodes: Vec<&Node> = list.children_named("MorphHint").collect();
        if nodes.is_empty() {
            return Vec::new();
        }
        if tween != Tween::Shape {
            self.note(
                Severity::Warning,
                place,
                "shape hints on a frame that is not a shape tween were not imported",
            );
            return Vec::new();
        }
        if nodes.len() > MAX_SHAPE_HINTS {
            self.note(
                Severity::Warning,
                place,
                format!(
                    "the shape tween has {} shape hints; at most {MAX_SHAPE_HINTS} are kept, so none were imported",
                    nodes.len()
                ),
            );
            return Vec::new();
        }
        let mut hints = Vec::with_capacity(nodes.len());
        for (index, node) in nodes.iter().enumerate() {
            let start = node.attr("startPoint").and_then(parse_point);
            let end = node.attr("endPoint").and_then(parse_point);
            match (start, end) {
                (Some(start), Some(end)) => hints.push(ShapeHint::new(start, end)),
                _ => {
                    self.note(
                        Severity::Warning,
                        place,
                        format!(
                            "shape hint {} is malformed, so no shape hints were imported",
                            hint_letter(index)
                        ),
                    );
                    return Vec::new();
                }
            }
        }
        hints
    }
}
