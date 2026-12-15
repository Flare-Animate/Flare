use super::*;
use crate::{check, default_layout, from_json, to_json};

#[test]
fn a_panel_floats_closes_and_comes_back_docked() {
    let mut layout = default_layout();
    layout
        .float(Pane::Color, FLOAT_AT, FLOAT_SIZE)
        .expect("floats");
    assert!(layout.is_floating(Pane::Color));
    check(&layout).expect("still every panel once");
    layout.moved_floating(Pane::Color, [10.0, 20.0], [300.0, 200.0]);
    let read = from_json(&to_json(&layout).expect("json")).expect("read back");
    assert_eq!(read.floating.first().map(|f| f.at), Some([10.0, 20.0]));
    layout.close(Pane::Color).expect("closes");
    assert!(layout.is_closed(Pane::Color) && !layout.is_floating(Pane::Color));
    check(&layout).expect("closed counts");
    assert!(layout.reveal(Pane::Color), "Window docks it again");
    assert!(!layout.is_closed(Pane::Color));
    check(&layout).expect("docked once");
}

#[test]
fn a_floating_panel_docks_again_and_the_frame_stays_docked() {
    let mut layout = default_layout();
    layout
        .float(Pane::Info, FLOAT_AT, FLOAT_SIZE)
        .expect("floats");
    layout.dock(Pane::Info);
    assert!(!layout.is_floating(Pane::Info));
    check(&layout).expect("docked once");
    for pane in [Pane::Stage, Pane::Timeline, Pane::Tools, Pane::Output] {
        assert!(layout.float(pane, FLOAT_AT, FLOAT_SIZE).is_err());
        assert!(layout.close(pane).is_err());
    }
}
