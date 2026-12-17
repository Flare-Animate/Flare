//! The fill a drawing command gives its shape: `--fill-gradient` and `--fill-picture` on
//! `draw-rect`. The fill itself is `flare_tools::paint::painted_shape` (tested there); here the
//! wiring, the success and the refusals that change nothing are checked.

use super::*;

#[test]
fn draw_rect_takes_a_gradient_at_an_angle_and_draws_one_element() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    json(&["new", &file]);
    let drawn = json(&[
        "draw-rect",
        &file,
        "--rect",
        "0",
        "0",
        "40",
        "40",
        "--merge",
        "--fill-gradient",
        "90",
        "--stop",
        "0:#ff0000",
        "--stop",
        "1:#0000ff",
    ]);
    assert_eq!(drawn["drawn"], true);
    assert_eq!(
        drawn["elements"].as_array().map(Vec::len),
        Some(1),
        "the fill, with no outline"
    );
}

#[test]
fn a_gradient_without_stops_or_a_picture_not_in_the_library_draws_nothing() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    json(&["new", &file]);
    let saved = std::fs::read(&file).expect("file");
    let refused = |args: &[&str], says: &str| {
        let output = run(args);
        assert!(!output.status.success(), "{args:?} is refused");
        let text = String::from_utf8_lossy(&output.stderr).into_owned();
        assert!(text.contains(says), "{args:?}: {text}");
    };
    refused(
        &[
            "draw-rect",
            &file,
            "--rect",
            "0",
            "0",
            "40",
            "40",
            "--fill-gradient",
            "0",
        ],
        "gradient",
    );
    refused(
        &[
            "draw-rect",
            &file,
            "--rect",
            "0",
            "0",
            "40",
            "40",
            "--fill-picture",
            "00000000-0000-0000-0000-000000000001",
        ],
        "bitmap",
    );
    refused(
        &[
            "draw-rect",
            &file,
            "--rect",
            "0",
            "0",
            "40",
            "40",
            "--tiled",
        ],
        "--fill-picture",
    );
    assert_eq!(
        std::fs::read(&file).expect("file"),
        saved,
        "nothing changed"
    );
}
