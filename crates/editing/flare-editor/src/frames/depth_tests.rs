//! Depth keys (Layer Depth) through frame edits: a key after an inserted or removed frame moves
//! with it, and a key on a frame that is taken out goes.

use super::*;
use flare_document::DepthKey;

fn keyed(f: &mut Fixture, keys: Vec<DepthKey>) {
    let id = layer(f).id();
    f.session
        .apply([Command::UpdateLayer {
            scene: f.scene,
            layer: id,
            change: flare_commands::LayerChange::DepthKeys(keys),
        }])
        .expect("keys");
}

fn frames_of(f: &Fixture) -> Vec<(u32, f64)> {
    layer(f)
        .depth_keys()
        .iter()
        .map(|k| (k.frame(), k.depth()))
        .collect()
}

#[test]
fn depth_keys_after_an_inserted_or_removed_frame_move_with_the_spans_and_undo_together() {
    let mut f = fixture(vec![shape_span(0, 5), shape_span(5, 5)]);
    keyed(
        &mut f,
        vec![
            DepthKey::new(0, 0.0),
            DepthKey::new(3, 60.0),
            DepthKey::new(7, 90.0),
        ],
    );
    let cmds = insert_frame(f.scene, layer(&f), 3);
    run(&mut f, cmds);
    assert_eq!(frames_of(&f), vec![(0, 0.0), (3, 60.0), (8, 90.0)]);
    let cmds = remove_frame(f.scene, layer(&f), 3);
    run(&mut f, cmds);
    assert_eq!(
        frames_of(&f),
        vec![(0, 0.0), (7, 90.0)],
        "the key on the taken frame goes"
    );
    f.session.undo();
    assert_eq!(frames_of(&f), vec![(0, 0.0), (3, 60.0), (8, 90.0)]);
}

#[test]
fn a_range_taken_out_drops_its_keys_and_moves_the_rest_back() {
    let mut f = fixture(vec![shape_span(0, 5), shape_span(5, 5)]);
    keyed(
        &mut f,
        vec![
            DepthKey::new(0, 0.0),
            DepthKey::new(2, 20.0),
            DepthKey::new(4, 40.0),
            DepthKey::new(8, 80.0),
        ],
    );
    let cmds = remove_frames(f.scene, layer(&f), 2, 4);
    run(&mut f, cmds);
    assert_eq!(frames_of(&f), vec![(0, 0.0), (5, 80.0)]);
}
