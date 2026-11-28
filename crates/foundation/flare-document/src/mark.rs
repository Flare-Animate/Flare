//! The colors a keyframe can be marked with in the timeline, by name, so every surface offers the
//! same few and a mark can be asked for as "red" as well as by hex.

use flare_core::Rgba8;

/// The named keyframe marks, in the order the timeline's menu lists them. Picked to stay apart
/// from each other and from the black keyframe dot on both the dark and the light theme.
pub const KEYFRAME_MARKS: [(&str, Rgba8); 8] = [
    ("red", Rgba8::opaque(0xE5, 0x48, 0x4D)),
    ("orange", Rgba8::opaque(0xF5, 0x8A, 0x2E)),
    ("yellow", Rgba8::opaque(0xF2, 0xCC, 0x30)),
    ("green", Rgba8::opaque(0x4C, 0xC0, 0x5A)),
    ("cyan", Rgba8::opaque(0x3C, 0xC8, 0xD8)),
    ("blue", Rgba8::opaque(0x4A, 0x7D, 0xF0)),
    ("purple", Rgba8::opaque(0xA2, 0x5C, 0xE8)),
    ("pink", Rgba8::opaque(0xF0, 0x6E, 0xB8)),
];

/// A keyframe mark from a name in [`KEYFRAME_MARKS`] (any case) or `RRGGBB` hex. `Some(None)`
/// for "none", which takes a mark off; `None` for anything else. Alpha is not taken: a mark is
/// always opaque.
pub fn parse_keyframe_mark(text: &str) -> Option<Option<Rgba8>> {
    let text = text.trim();
    if text.eq_ignore_ascii_case("none") {
        return Some(None);
    }
    if let Some((_, color)) = KEYFRAME_MARKS
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(text))
    {
        return Some(Some(*color));
    }
    let hex = text.trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    Rgba8::from_hex(hex).map(Some)
}

/// The name of a mark when it is one of [`KEYFRAME_MARKS`], else its `#RRGGBB` hex, for the
/// command line, the MCP server and the interface to report it the same way.
pub fn keyframe_mark_name(mark: Rgba8) -> String {
    KEYFRAME_MARKS
        .iter()
        .find(|(_, color)| *color == mark)
        .map_or_else(
            || format!("#{:02X}{:02X}{:02X}", mark.r, mark.g, mark.b),
            |(name, _)| (*name).to_owned(),
        )
}
