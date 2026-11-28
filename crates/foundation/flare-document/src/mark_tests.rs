use std::num::NonZeroU32;

use flare_core::Rgba8;

use crate::{Content, FrameSpan, KEYFRAME_MARKS, keyframe_mark_name, parse_keyframe_mark};

#[test]
fn every_named_mark_parses_by_name_in_any_case_and_reports_its_name_back() {
    for (name, color) in KEYFRAME_MARKS {
        assert_eq!(parse_keyframe_mark(name), Some(Some(color)));
        assert_eq!(parse_keyframe_mark(&name.to_uppercase()), Some(Some(color)));
        assert_eq!(keyframe_mark_name(color), name);
    }
}

#[test]
fn a_mark_is_a_name_six_digit_hex_or_none_and_nothing_else() {
    assert_eq!(
        parse_keyframe_mark("#102030"),
        Some(Some(Rgba8::opaque(0x10, 0x20, 0x30)))
    );
    assert_eq!(parse_keyframe_mark(" None "), Some(None));
    for junk in ["", "reddish", "#12345", "10203040", "#zzzzzz"] {
        assert_eq!(parse_keyframe_mark(junk), None, "{junk:?}");
    }
    assert_eq!(keyframe_mark_name(Rgba8::opaque(1, 2, 255)), "#0102FF");
}

#[test]
fn a_span_keeps_its_mark_opaque_and_through_a_rebuild() {
    let span = FrameSpan::new(0, NonZeroU32::MIN, Content::Empty)
        .with_mark(Some(Rgba8::new(10, 20, 30, 40)));
    assert_eq!(span.mark(), Some(Rgba8::opaque(10, 20, 30)));
    let rebuilt = FrameSpan::new(3, NonZeroU32::MIN, Content::Empty).with_motion_of(&span);
    assert_eq!(rebuilt.mark(), span.mark());
    assert_eq!(span.with_mark(None).mark(), None);
}
