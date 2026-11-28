#![allow(clippy::expect_used)]

//! A video brought into the Library only, to be placed on the timeline later.

use super::super::*;
use super::{fixture, picture, small_plan};

#[test]
fn a_video_brought_to_the_library_makes_its_symbol_and_no_layer() {
    let mut f = fixture();
    let plan = small_plan(&f);
    let placed = place(
        f.session.document(),
        Destination::Library,
        "clip",
        "  ",
        &plan,
        vec![picture(1), picture(2)],
        Soundtrack::Silent,
    )
    .expect("placed");
    assert_eq!((placed.layer, placed.at, placed.frames), (None, None, 2));
    f.session.apply(placed.commands).expect("applies");
    let document = f.session.document();
    assert_eq!(
        document.scenes()[0].timeline().layers().len(),
        1,
        "no layer"
    );
    let symbol = document.symbol(placed.symbol).expect("in the library");
    assert_eq!(
        symbol.video().map(flare_document::VideoSource::file),
        Some("clip"),
        "a blank file name falls back to the symbol's"
    );
    assert_eq!(document.bitmaps().len(), 2);
}
