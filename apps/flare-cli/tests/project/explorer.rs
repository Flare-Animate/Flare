//! `flare info --tree`: the movie as an outline, the tree the desktop Movie Explorer draws.

use super::*;

#[test]
fn the_outline_lists_the_scene_its_layer_and_the_keyframe_with_its_shape() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    json(&["new", &file]);
    json(&["draw-rect", &file, "--rect", "0", "0", "10", "10"]);
    let tree = json(&["info", &file, "--tree"]);
    let outline = &tree["outline"];
    let scene = &outline["scenes"][0];
    assert_eq!(scene["index"], 0);
    let layer = &scene["layers"][0];
    assert_eq!(layer["keyframes"][0]["start"], 0);
    assert_eq!(layer["keyframes"][0]["elements"][0]["kind"], "shape");
    assert_eq!(outline["symbols"], serde_json::json!([]));
    let summary = json(&["info", &file]);
    assert!(
        summary.get("outline").is_none(),
        "the plain summary is unchanged"
    );
}
