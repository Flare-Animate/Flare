//! `flare fill gradient` and `flare fill bitmap`: the wiring of `flare_tools::paint::set_fill` to
//! the command line, the saved project, and the refusals that change nothing.

use super::*;

/// A project whose frame 0 holds a library bitmap (element 0) and a rectangle drawn over it
/// (element 1). Returns the file and the bitmap's id.
fn with_bitmap_and_shape(dir: &Path) -> (String, String) {
    let file = path(dir);
    json(&["new", &file]);
    json(&[
        "draw-rect",
        &file,
        "--rect",
        "0",
        "0",
        "30",
        "20",
        "--color",
        "ff0000",
    ]);
    let converted = json(&["convert-to-bitmap", &file, "--scale", "4"]);
    json(&[
        "draw-rect",
        &file,
        "--rect",
        "0",
        "0",
        "40",
        "40",
        "--color",
        "00ff00",
    ]);
    let bitmap = converted["bitmap"]
        .as_str()
        .expect("the bitmap's id")
        .to_owned();
    (file, bitmap)
}

fn fails(args: &[&str]) -> String {
    let output = run(args);
    assert!(!output.status.success(), "{args:?} should be refused");
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn a_radial_gradient_with_stops_is_set_on_the_shape_and_drawn() {
    let dir = tempfile::tempdir().expect("dir");
    let (file, _) = with_bitmap_and_shape(dir.path());
    let set = json(&[
        "fill",
        "gradient",
        &file,
        "--at",
        "0",
        "--element",
        "1",
        "--kind",
        "radial",
        "--from",
        "20,20",
        "--to",
        "40,20",
        "--stop",
        "0:#ff0000",
        "--stop",
        "0.5:#00ff00",
        "--stop",
        "1:#0000ff",
        "--spread",
        "reflect",
    ]);
    assert_eq!(set["changed"], true, "{set}");
    // The stage is 40 wide, so the centre of the radial (20,20) is red, and its edge is blue.
    let out = dir.path().join("radial.png").to_string_lossy().into_owned();
    json(&["export", &file, &out, "--frame", "0"]);
    let image = read_png(&out);
    // The pixel centre is half a unit from the centre point, so it is almost pure red.
    let centre = pixel(&image, 20, 20);
    assert!(
        centre[0] > 230 && centre[1] < 25 && centre[2] == 0,
        "{centre:?}"
    );
    assert_ne!(pixel(&image, 38, 20), [255, 0, 0, 255]);
}

#[test]
fn a_bitmap_fill_names_a_library_picture_and_the_same_setting_changes_nothing() {
    let dir = tempfile::tempdir().expect("dir");
    let (file, bitmap) = with_bitmap_and_shape(dir.path());
    let args = [
        "fill",
        "bitmap",
        &file,
        "--at",
        "0",
        "--element",
        "1",
        "--bitmap",
        &bitmap,
        "--tiled",
        "--matrix",
        "0.5,0,0,0.5,0,0",
    ];
    assert_eq!(json(&args)["changed"], true);
    assert_eq!(
        json(&args)["changed"],
        false,
        "the same fill again changes nothing"
    );
}

#[test]
fn refusals_name_the_fault_and_leave_the_project_as_it_was() {
    let dir = tempfile::tempdir().expect("dir");
    let (file, bitmap) = with_bitmap_and_shape(dir.path());
    let before = std::fs::read(&file).expect("bytes");
    let at: [&str; 7] = ["fill", "gradient", &file, "--at", "0", "--element", "1"];
    let cases: Vec<Vec<&str>> = vec![
        // One stop is not a gradient.
        [
            &at[..],
            &["--from", "0,0", "--to", "5,0", "--stop", "0:#000000"],
        ]
        .concat(),
        // Stops out of order.
        [
            &at[..],
            &[
                "--from",
                "0,0",
                "--to",
                "5,0",
                "--stop",
                "0.8:#000000",
                "--stop",
                "0.1:#ffffff",
            ],
        ]
        .concat(),
        // Not a number.
        [
            &at[..],
            &[
                "--from",
                "NaN,0",
                "--to",
                "5,0",
                "--stop",
                "0:#000000",
                "--stop",
                "1:#ffffff",
            ],
        ]
        .concat(),
        // A stop past the end.
        [
            &at[..],
            &[
                "--from",
                "0,0",
                "--to",
                "5,0",
                "--stop",
                "1.5:#000000",
                "--stop",
                "1:#ffffff",
            ],
        ]
        .concat(),
        // Two stops on one point.
        [
            &at[..],
            &[
                "--from",
                "1,1",
                "--to",
                "1,1",
                "--stop",
                "0:#000000",
                "--stop",
                "1:#ffffff",
            ],
        ]
        .concat(),
    ];
    for args in &cases {
        let text = fails(args);
        assert!(!text.is_empty(), "a reason is given for {args:?}");
    }
    let missing = fails(&[
        "fill",
        "bitmap",
        &file,
        "--at",
        "0",
        "--element",
        "1",
        "--bitmap",
        "00000000-0000-4000-8000-000000000000",
    ]);
    assert!(missing.contains("no bitmap"), "{missing}");
    assert!(!bitmap.is_empty());
    assert_eq!(
        std::fs::read(&file).expect("bytes"),
        before,
        "nothing was written"
    );
}

#[test]
fn an_angle_lays_a_linear_gradient_across_the_bounds_and_refuses_what_is_not_one() {
    let dir = tempfile::tempdir().expect("dir");
    let (file, _) = with_bitmap_and_shape(dir.path());
    let at: [&str; 7] = ["fill", "gradient", &file, "--at", "0", "--element", "1"];
    let stops = ["--stop", "0:#ff0000", "--stop", "1:#0000ff"];
    json(&[&at[..], &["--angle", "45"], &stops].concat());
    let saved = std::fs::read(&file).expect("file");
    let radial = fails(&[&at[..], &["--angle", "45", "--kind", "radial"], &stops].concat());
    assert!(radial.contains("angle"), "{radial}");
    let both = fails(
        &[
            &at[..],
            &["--angle", "45", "--from", "0,0", "--to", "1,1"],
            &stops,
        ]
        .concat(),
    );
    assert!(!both.is_empty());
    let length = fails(&[&at[..], &["--angle", "45", "--length", "0"], &stops].concat());
    assert!(length.contains("length"), "{length}");
    assert_eq!(
        std::fs::read(&file).expect("file"),
        saved,
        "refusals changed nothing"
    );
}
