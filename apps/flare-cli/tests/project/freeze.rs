//! `flare freeze`: the wiring of `flare_runtime::freeze_effects` and `unfreeze_effects` to the
//! command line. How frames are drawn and put back is tested in the runtime; here the options,
//! the saved project, the picture it exports, the SWF that keeps the effect, and a refusal.

use super::*;

fn project(dir: &Path) -> String {
    let file = path(dir);
    json(&[
        "new",
        &file,
        "--width",
        "100",
        "--height",
        "60",
        "--background",
        "FFFFFF",
    ]);
    json(&[
        "draw-rect",
        &file,
        "--rect",
        "10",
        "10",
        "20",
        "20",
        "--color",
        "FF0000",
    ]);
    file
}

fn exported(dir: &Path, file: &str, name: &str) -> (Vec<u8>, u32, u32) {
    let out = dir.join(name).to_string_lossy().into_owned();
    json(&["export", file, &out]);
    read_png(&out)
}

#[test]
fn a_layers_shadow_is_frozen_into_a_picture_the_swf_keeps_and_unfrozen_back() {
    let dir = tempfile::tempdir().expect("dir");
    let file = project(dir.path());
    let refused = run(&["freeze", &file]);
    assert!(!refused.status.success(), "no effect, nothing to freeze");
    assert!(String::from_utf8_lossy(&refused.stderr).contains("nothing to freeze"));

    json(&[
        "fx",
        "add",
        &file,
        "drop-shadow",
        "distance=10",
        "angle=0",
        "blur=0",
        "opacity=100",
    ]);
    let before = exported(dir.path(), &file, "before.png");
    let frozen = json(&["freeze", &file]);
    assert_eq!(frozen["frozen_keyframes"], 1);
    assert_eq!(frozen["bitmaps"], 1);
    let info = json(&["info", &file]);
    assert_eq!(
        info["scenes"][0]["layers"][0]["frozen"],
        serde_json::json!([0])
    );
    let after = exported(dir.path(), &file, "after.png");
    for (x, y) in [(20, 20), (35, 20), (50, 20)] {
        assert_eq!(pixel(&after, x, y), pixel(&before, x, y), "at ({x}, {y})");
    }

    let out = dir.path().join("movie.swf").to_string_lossy().into_owned();
    let report = json(&["publish-swf", &file, &out]);
    let said = |text: &str| {
        report["diagnostics"]
            .as_array()
            .expect("list")
            .iter()
            .any(|d| d["message"].as_str().is_some_and(|m| m.contains(text)))
    };
    assert!(!said("layer effects"), "the frozen shadow is in the SWF");

    let thawed = json(&["freeze", &file, "--unfreeze"]);
    assert_eq!(thawed["frozen_keyframes"], 0);
    assert_eq!(thawed["bitmaps"], 0);
    let info = json(&["info", &file]);
    assert_eq!(
        info["scenes"][0]["layers"][0]["frozen"],
        serde_json::json!([])
    );
}
