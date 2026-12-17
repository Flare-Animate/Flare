use super::*;

use super::only_layer::drawn;

#[test]
fn solo_layers_alone_show_on_the_stage_and_every_layer_is_exported() {
    let top = shape_layer("top", 0.0, 10.0, false, true).with_solo(true);
    let bottom = shape_layer("bottom", 20.0, 30.0, false, true);
    let folder_id = LayerId::new();
    let folder = Layer::new(folder_id, "folder", vec![])
        .expect("layer")
        .with_folder(true)
        .with_solo(true);
    let inner = shape_layer("inner", 0.0, 10.0, false, true).with_parent(Some(folder_id));
    let (doc, id) = masked_scene(vec![
        top.clone(),
        bottom.clone(),
        folder.clone(),
        inner.clone(),
    ]);
    let layers = [&top, &bottom, &inner];
    let stage = evaluate_frame_without_camera(&doc, id, 0).expect("eval");
    assert_eq!(drawn(&stage, &layers), vec!["inner", "top"]);
    let export = evaluate_frame(&doc, id, 0).expect("eval");
    assert_eq!(drawn(&export, &layers), vec!["bottom", "inner", "top"]);
}

#[test]
fn a_solo_layer_in_a_folder_keeps_the_folder_but_not_its_other_layers() {
    let folder_id = LayerId::new();
    let folder = Layer::new(folder_id, "folder", vec![])
        .expect("layer")
        .with_folder(true);
    let solo = shape_layer("solo", 0.0, 10.0, false, true)
        .with_parent(Some(folder_id))
        .with_solo(true);
    let other = shape_layer("other", 0.0, 10.0, false, true).with_parent(Some(folder_id));
    let (doc, id) = masked_scene(vec![folder, solo.clone(), other.clone()]);
    let stage = evaluate_frame_without_camera(&doc, id, 0).expect("eval");
    assert_eq!(drawn(&stage, &[&solo, &other]), vec!["solo"]);
}
