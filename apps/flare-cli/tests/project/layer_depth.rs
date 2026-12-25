//! `flare layer depth | remove-depth-key | clear-depth-keys | attach | detach`: a layer's depth
//! behind the stage, its keys over time and its attachment to the camera.

use super::*;

fn layer_of(file: &str, index: usize) -> Value {
    json(&["info", file])["scenes"][0]["layers"][index].clone()
}

#[test]
fn depth_keys_and_attachment_are_set_read_and_undone_by_the_command_line() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    json(&["new", &file]);
    json(&["add-layer", &file, "Far"]);
    let id = layer_of(&file, 0)["id"].as_str().expect("id").to_owned();

    json(&["layer", "depth", &file, "--layer", &id, "--depth", "300"]);
    assert_eq!(layer_of(&file, 0)["depth"], 300.0);

    json(&[
        "layer", "depth", &file, "--layer", &id, "--depth", "600", "--frame", "10",
    ]);
    let keys = layer_of(&file, 0)["depth_keys"].clone();
    assert_eq!(
        keys.as_array().expect("keys").len(),
        2,
        "frame 0 keeps the old depth"
    );
    assert_eq!(keys[1]["frame"], 10);

    let refused = run(&["layer", "depth", &file, "--layer", &id, "--depth", "5"]);
    assert!(
        !refused.status.success(),
        "a plain depth is refused while keys decide it"
    );

    json(&[
        "layer",
        "remove-depth-key",
        &file,
        "--layer",
        &id,
        "--frame",
        "10",
    ]);
    assert_eq!(
        layer_of(&file, 0)["depth_keys"]
            .as_array()
            .expect("keys")
            .len(),
        1
    );

    json(&["layer", "attach", &file, "--layer", &id]);
    assert_eq!(layer_of(&file, 0)["attached"], true);
    json(&["layer", "detach", &file, "--layer", &id]);
    assert_eq!(layer_of(&file, 0)["attached"], false);

    json(&["layer", "clear-depth-keys", &file, "--layer", &id]);
    assert!(
        layer_of(&file, 0)["depth_keys"]
            .as_array()
            .expect("keys")
            .is_empty()
    );
}

#[test]
fn a_negative_depth_puts_the_layer_in_front_of_the_stage() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    json(&["new", &file]);
    json(&["add-layer", &file, "Front"]);
    let id = layer_of(&file, 0)["id"].as_str().expect("id").to_owned();
    json(&["layer", "depth", &file, "--layer", &id, "--depth", "-200"]);
    assert_eq!(layer_of(&file, 0)["depth"], -200.0);
}

#[test]
fn a_deep_layer_moves_half_as_far_as_the_stage_when_the_camera_pans_and_the_export_shows_it() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    json(&["new", &file, "--width", "200", "--height", "100"]);
    json(&[
        "draw-rect",
        &file,
        "--rect",
        "140",
        "40",
        "20",
        "20",
        "--color",
        "FF0000",
        "--duration",
        "4",
    ]);
    let id = layer_of(&file, 0)["id"].as_str().expect("id").to_owned();
    json(&["layer", "depth", &file, "--layer", &id, "--depth", "1000"]);
    // The camera pans 50 px to the right: a layer on the stage plane moves 50 px, one 1000 px back
    // half as far (FOCAL / (FOCAL + 1000) of it).
    json(&["camera", &file, "--x", "150", "--y", "50"]);
    let out = dir.path().join("f0.png").to_string_lossy().into_owned();
    json(&["export", &file, &out, "--frame", "0"]);
    let picture = read_png(&out);
    assert_eq!(
        pixel(&picture, 125, 50)[..3],
        [255, 0, 0],
        "the square moved half as far as the pan: its centre is at 125"
    );
    assert_eq!(
        pixel(&picture, 100, 50)[..3],
        [255, 255, 255],
        "and is no longer where it stood on the stage plane"
    );
}
