//! A movie's color transforms become instance color effects, kept from frame to frame as a
//! player keeps them.
#![allow(clippy::expect_used)]

use flare_document::{ColorEffect, ColorTransform, Content};
use flare_import::{Severity, import_swf_bytes};
use swf::{FillStyle, Fixed8, PlaceObjectAction, Tag};

#[allow(dead_code)] // The shared movie builders; this file needs only some of them.
mod swf_support;
use swf_support::{bytes, header, placement, red, square};

fn with_color(mut tag: Tag<'static>, color: swf::ColorTransform) -> Tag<'static> {
    if let Tag::PlaceObject(place) = &mut tag {
        place.color_transform = Some(color);
    }
    tag
}

fn faded(alpha: f32) -> swf::ColorTransform {
    swf::ColorTransform {
        a_multiply: Fixed8::from_f32(alpha),
        ..swf::ColorTransform::IDENTITY
    }
}

/// Each keyframe's first frame and effect, and the notes that speak of color.
type Read = (Vec<(u32, ColorEffect)>, Vec<(Severity, String)>);

fn effects(data: &[u8]) -> Read {
    let imported = import_swf_bytes(data).expect("import");
    let spans = imported.document.scenes()[0].timeline().layers()[0].spans();
    let effects = spans
        .iter()
        .map(|span| match span.content() {
            Content::Instance(instance) => (span.start(), instance.color_effect()),
            other => panic!("{other:?}"),
        })
        .collect();
    let notes = imported
        .diagnostics
        .iter()
        .filter(|d| d.message.contains("color"))
        .map(|d| (d.severity, d.message.clone()))
        .collect();
    (effects, notes)
}

#[test]
fn a_fade_is_read_frame_by_frame_and_a_move_keeps_the_color() {
    let mut header = header(100.0, 100.0, 24.0);
    header.num_frames = 3;
    let data = bytes(
        &header,
        &[
            square(1, 10.0, FillStyle::Color(red())),
            placement(PlaceObjectAction::Place(1), 1, Some((0.0, 0.0))),
            Tag::ShowFrame,
            with_color(placement(PlaceObjectAction::Modify, 1, None), faded(0.5)),
            Tag::ShowFrame,
            // Only the matrix changes: the fade stays.
            placement(PlaceObjectAction::Modify, 1, Some((5.0, 0.0))),
            Tag::ShowFrame,
            Tag::End,
        ],
    );
    let (effects, notes) = effects(&data);
    let half = ColorEffect::Advanced(ColorTransform {
        multiply: [1.0, 1.0, 1.0, 0.5],
        add: [0.0; 4],
    });
    assert_eq!(effects, vec![(0, ColorEffect::None), (1, half), (2, half)]);
    assert!(notes.is_empty(), "{notes:?}");
}

#[test]
fn a_transform_beyond_animates_range_is_brought_into_it_with_a_note() {
    let mut header = header(100.0, 100.0, 24.0);
    header.num_frames = 1;
    let bright = swf::ColorTransform {
        r_multiply: Fixed8::from_f32(3.0),
        r_add: 400,
        ..swf::ColorTransform::IDENTITY
    };
    let data = bytes(
        &header,
        &[
            square(1, 10.0, FillStyle::Color(red())),
            with_color(placement(PlaceObjectAction::Place(1), 1, None), bright),
            Tag::ShowFrame,
            Tag::End,
        ],
    );
    let (effects, notes) = effects(&data);
    let ColorEffect::Advanced(kept) = effects[0].1 else {
        panic!("{effects:?}");
    };
    assert_eq!((kept.multiply[0], kept.add[0]), (1.0, 255.0));
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(notes[0].0, Severity::Info);
}
