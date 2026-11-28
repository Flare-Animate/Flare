#![allow(clippy::expect_used)]

use flare_document::Content;

use super::tests::{fixture, layers};
use super::*;

/// The video on a layer of its own from frame 4, three frames long.
fn on_timeline() -> (super::tests::Fixture, flare_core::LayerId) {
    let mut f = fixture();
    let placed = place(
        f.session.document(),
        f.scene,
        AssetId::Video(f.video),
        Track::NewLayer,
        4,
    )
    .expect("placed");
    let layer = placed.layer;
    f.session.apply(placed.commands).expect("applies");
    (f, layer)
}

/// (start, duration, first frame shown) of the clip on `layer`.
fn clip(f: &super::tests::Fixture, layer: flare_core::LayerId) -> (u32, u32, u32) {
    let all = layers(f);
    let found = all.iter().find(|l| l.id() == layer).expect("layer");
    let span = &found.spans()[0];
    let Content::Instance(instance) = span.content() else {
        panic!("an instance")
    };
    (
        span.start(),
        span.duration().get(),
        instance.playback().first_frame,
    )
}

#[test]
fn trimming_the_start_keeps_the_end_and_each_picture_on_its_frame() {
    let (mut f, layer) = on_timeline();
    let found = layers(&f)
        .into_iter()
        .find(|l| l.id() == layer)
        .expect("layer");
    let commands = trim_start(f.scene, &found, 4, 5).expect("trimmed");
    f.session.apply(commands).expect("applies");
    assert_eq!(clip(&f, layer), (5, 2, 1), "starts a picture in");
    let found = layers(&f)
        .into_iter()
        .find(|l| l.id() == layer)
        .expect("layer");
    let commands = trim_start(f.scene, &found, 5, 4).expect("back out");
    f.session.apply(commands).expect("applies");
    assert_eq!(
        clip(&f, layer),
        (4, 3, 0),
        "dragged back, it shows the first again"
    );
}

#[test]
fn a_trim_past_the_videos_first_picture_its_end_or_onto_a_keyframe_is_refused() {
    let (f, layer) = on_timeline();
    let found = layers(&f)
        .into_iter()
        .find(|l| l.id() == layer)
        .expect("layer");
    assert!(
        trim_start(f.scene, &found, 4, 3).is_none(),
        "no picture before the first"
    );
    assert!(trim_start(f.scene, &found, 4, 7).is_none(), "at its end");
    assert!(trim_start(f.scene, &found, 4, 4).is_none(), "unchanged");
    assert!(
        trim_start(f.scene, &found, 9, 5).is_none(),
        "no keyframe there"
    );
    // A drawing on the first layer: its start moves left only into empty frames.
    let drawing = layers(&f)[0].clone();
    assert!(trim_start(f.scene, &drawing, 0, 3).is_some());
}

#[test]
fn an_asset_is_removed_only_when_nothing_shows_it() {
    let (mut f, layer) = on_timeline();
    let video = AssetId::Video(f.video);
    assert!(matches!(
        remove(f.session.document(), video),
        Err(MediaRefusal::InUse(name)) if name == "walk"
    ));
    let remove_layer = flare_commands::Command::RemoveLayer {
        scene: f.scene,
        layer,
    };
    f.session
        .apply(vec![remove_layer])
        .expect("removes the clip");
    let commands = remove(f.session.document(), video).expect("unused now");
    f.session.apply(commands).expect("applies");
    let document = f.session.document();
    assert!(document.symbol(f.video).is_none());
    assert_eq!(document.bitmaps().len(), 1, "its two pictures went with it");
    let commands = remove(document, AssetId::Image(f.image)).expect("unused");
    f.session.apply(commands).expect("applies");
    assert!(f.session.document().bitmaps().is_empty());
    assert_eq!(
        remove(f.session.document(), video),
        Err(MediaRefusal::NoSuchAsset)
    );
}

#[test]
fn both_ends_are_trimmed_in_one_step_and_nothing_asked_is_nothing_done() {
    let (mut f, layer) = on_timeline();
    let document = f.session.document();
    assert!(trim(document, f.scene, layer, 4, None, None).is_none());
    assert!(
        trim(document, f.scene, layer, 4, Some(4), Some(7)).is_none(),
        "unchanged"
    );
    assert!(
        trim(document, f.scene, layer, 4, None, Some(4)).is_none(),
        "no length"
    );
    let commands = trim(document, f.scene, layer, 4, Some(5), Some(9)).expect("trimmed");
    f.session.apply(commands).expect("applies");
    assert_eq!(
        clip(&f, layer),
        (5, 4, 1),
        "starts a picture in, runs to frame 8"
    );
    assert!(f.session.undo(), "one undo step");
    assert_eq!(clip(&f, layer), (4, 3, 0));
}
