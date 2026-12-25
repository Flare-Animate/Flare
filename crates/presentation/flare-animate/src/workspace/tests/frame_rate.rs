//! Changing the frame rate of a project after it is made, from the document's properties.

use super::*;
use flare_core::FrameRate;

fn rate(ws: &Workspace) -> FrameRate {
    ws.document().frame_rate()
}

#[test]
fn a_new_rate_is_one_undo_step_and_one_out_of_range_is_refused_with_a_message() {
    let mut ws = workspace();
    let before = rate(&ws);
    ws.set_frame_rate(12.5);
    assert_eq!(rate(&ws), FrameRate::new(25, 2).expect("rate"));
    ws.undo();
    assert_eq!(rate(&ws), before);
    for bad in [0.0, 500.0, f64::NAN] {
        ws.set_frame_rate(bad);
        assert_eq!(rate(&ws), before, "{bad}");
        assert!(ws.status().is_some(), "{bad} says why");
    }
}
