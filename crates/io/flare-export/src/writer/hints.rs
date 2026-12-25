//! Shape hints: a shape tween's `<MorphShape>` holds its `<morphHintsList>`, on the keyframe that starts it.

use flare_document::ShapeHint;

use super::*;

/// A shape tween's `<MorphShape>`: Animate's morph cache (`morphSegments`, left empty here, since
/// Animate rebuilds it) and the `<morphHintsList>`, one `<MorphHint>` per hint in letter order.
/// Each record carries its point on the start keyframe and on the end keyframe. Animate saves
/// this layout, with the list inside the MorphShape, in the files observed (see docs/FLASH-FORMATS.md).
pub(super) fn write_hints(out: &mut Xml, hints: &[ShapeHint]) {
    out.open("MorphShape", []);
    out.empty("morphSegments", []);
    out.open("morphHintsList", []);
    for hint in hints {
        out.empty(
            "MorphHint",
            [
                a("startPoint", point(hint.start().as_vec().into())),
                a("endPoint", point(hint.end().as_vec().into())),
                // Animate writes 0 here in every file observed; the reader does not use it.
                a("key", 0),
            ],
        );
    }
    out.close("morphHintsList");
    out.close("MorphShape");
}

/// `"x, y"` in the morph point form: each coordinate is a signed 24.8 fixed-point number of
/// twips, written in hexadecimal as `#WHOLE.FRACTION` (`#FFFFFB.FB` is -1029 twips).
fn point((x, y): (f64, f64)) -> String {
    format!("{}, {}", coordinate(x), coordinate(y))
}

fn coordinate(pixels: f64) -> String {
    // Twips are whole, so a hint lands on the nearest twip (1/20 px).
    let twips = (pixels * TWIPS_PER_PX).round() as i32;
    format!(
        "#{:X}.{:02X}",
        ((twips >> 8) as u32) & 0x00FF_FFFF,
        (twips & 0xFF) as u8
    )
}

#[cfg(test)]
mod tests {
    use super::coordinate;

    #[test]
    fn coordinates_are_the_morph_hex_form() {
        assert_eq!(coordinate(0.0), "#0.00");
        // 132 twips is 6.6 px: whole 0, fraction 0x84.
        assert_eq!(coordinate(6.6), "#0.84");
        // -1029 twips is -51.45 px.
        assert_eq!(coordinate(-51.45), "#FFFFFB.FB");
    }
}
