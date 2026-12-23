use super::*;
use egui::epaint::Mesh;
use egui::{Color32, Rect};

fn squares(count: usize) -> ClippedPrimitive {
    let mut mesh = Mesh::default();
    for i in 0..count {
        let at = egui::pos2(i as f32, 0.0);
        mesh.add_colored_rect(
            Rect::from_min_size(at, egui::vec2(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    ClippedPrimitive {
        clip_rect: Rect::EVERYTHING,
        primitive: Primitive::Mesh(mesh),
    }
}

#[test]
fn a_frame_the_card_takes_is_sent_whole() {
    let (kept, cut) = within_card(vec![squares(10), squares(10)], 1 << 28);
    assert_eq!(kept.len(), 2);
    assert!(!cut);
}

#[test]
fn a_frame_past_what_the_card_takes_is_cut_short() {
    // Each square is 4 vertices of 20 bytes: 800 bytes for ten.
    let (kept, cut) = within_card(vec![squares(10), squares(10), squares(10)], 2 * 1_700);
    assert_eq!(kept.len(), 2, "the third mesh would pass half the limit");
    assert!(cut);
}
