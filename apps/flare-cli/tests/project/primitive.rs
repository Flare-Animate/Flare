//! `flare draw rect-primitive|oval-primitive` and `flare primitive set|show`: the Rectangle and Oval
//! Primitives on the command line. The geometry is tested in `flare_tools::primitive`; here the
//! flags, a rendered pixel at a rounded corner, the options read back and the refusals.

use super::*;

fn project(dir: &tempfile::TempDir) -> String {
    let file = path(dir.path());
    json(&["new", &file, "--width", "100", "--height", "100"]);
    file
}

/// The stderr of a command that must fail.
fn json_error(args: &[&str]) -> String {
    let output = run(args);
    assert!(!output.status.success(), "expected a refusal: {args:?}");
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn render(dir: &tempfile::TempDir, file: &str) -> (Vec<u8>, u32, u32) {
    let out = dir.path().join("frame.png").to_string_lossy().into_owned();
    json(&["export", file, &out]);
    read_png(&out)
}

#[test]
fn a_rounded_rectangle_draws_with_its_corner_cut_and_its_radius_can_be_set_after() {
    let dir = tempfile::tempdir().expect("dir");
    let file = project(&dir);
    let drawn = json(&[
        "draw",
        "rect-primitive",
        &file,
        "--rect",
        "10",
        "10",
        "80",
        "80",
        "--color",
        "FF0000",
        "--radius",
        "20",
    ]);
    assert_eq!(drawn["shape"], "rect_primitive", "{drawn}");
    let image = render(&dir, &file);
    assert_eq!(
        pixel(&image, 50, 50),
        [255, 0, 0, 255],
        "the middle is filled"
    );
    assert_eq!(
        pixel(&image, 11, 11),
        [255, 255, 255, 255],
        "the rounded corner is cut"
    );
    // Square the top-left corner by setting the radii.
    let set = json(&[
        "primitive",
        "set",
        &file,
        "--at",
        "0",
        "--radii",
        "0",
        "0",
        "0",
        "0",
    ]);
    assert_eq!(set["changed"], true, "{set}");
    assert_eq!(
        set["primitive"]["radii"],
        serde_json::json!([0.0, 0.0, 0.0, 0.0])
    );
    let image = render(&dir, &file);
    assert_eq!(
        pixel(&image, 11, 11),
        [255, 0, 0, 255],
        "the corner is square now"
    );
    let shown = json(&["primitive", "show", &file, "--at", "0"]);
    assert_eq!(shown["primitive"]["kind"], "rect", "{shown}");
}

#[test]
fn an_oval_part_takes_its_angles_and_hole_and_an_open_arc_needs_a_stroke() {
    let dir = tempfile::tempdir().expect("dir");
    let file = project(&dir);
    json(&[
        "draw",
        "oval-primitive",
        &file,
        "--rect",
        "0",
        "0",
        "100",
        "100",
        "--color",
        "00FF00",
        "--stroke",
        "000000",
        "--arc-start",
        "0",
        "--arc-end",
        "270",
        "--inner",
        "50",
    ]);
    let shown = json(&["primitive", "show", &file, "--at", "0"]);
    assert_eq!(shown["primitive"]["end"], 270.0, "{shown}");
    assert_eq!(shown["primitive"]["inner"], 50.0, "{shown}");
    let image = render(&dir, &file);
    assert_eq!(
        pixel(&image, 50, 50),
        [255, 255, 255, 255],
        "the hole is open"
    );
    assert_eq!(
        pixel(&image, 80, 20),
        [255, 255, 255, 255],
        "the quarter past 270 is cut"
    );
    assert_eq!(
        pixel(&image, 20, 80),
        [0, 255, 0, 255],
        "the ring is filled"
    );
    // With a stroke an open arc is fine; an oval with no stroke cannot open (it would vanish).
    let plain_dir = tempfile::tempdir().expect("dir");
    let plain = project(&plain_dir);
    json(&[
        "draw",
        "oval-primitive",
        &plain,
        "--rect",
        "0",
        "0",
        "100",
        "100",
        "--color",
        "00FF00",
    ]);
    let refused = json_error(&[
        "primitive",
        "set",
        &plain,
        "--at",
        "0",
        "--end",
        "90",
        "--open",
    ]);
    assert!(refused.contains("stroke"), "{refused}");
    // An option the kind does not have is refused.
    let refused = json_error(&["primitive", "set", &file, "--at", "0", "--radius", "4"]);
    assert!(refused.contains("radii"), "{refused}");
}

#[test]
fn a_primitive_is_refused_out_of_range_and_an_empty_box_is_refused() {
    let dir = tempfile::tempdir().expect("dir");
    let file = project(&dir);
    let refused = json_error(&[
        "draw",
        "rect-primitive",
        &file,
        "--rect",
        "0",
        "0",
        "0",
        "10",
    ]);
    assert!(
        refused.contains("width") || refused.contains("height"),
        "{refused}"
    );
    json(&[
        "draw",
        "oval-primitive",
        &file,
        "--rect",
        "0",
        "0",
        "20",
        "20",
    ]);
    let refused = json_error(&["primitive", "set", &file, "--at", "0", "--inner", "120"]);
    assert!(refused.contains("99"), "{refused}");
}

#[test]
fn break_apart_makes_a_primitive_an_ordinary_shape_and_a_second_one_is_refused() {
    let dir = tempfile::tempdir().expect("dir");
    let file = project(&dir);
    json(&[
        "draw",
        "rect-primitive",
        &file,
        "--rect",
        "10",
        "10",
        "80",
        "80",
        "--color",
        "FF0000",
        "--radius",
        "20",
    ]);
    let broken = json(&["primitive", "break-apart", &file, "--at", "0"]);
    assert_eq!(broken["changed"], true, "{broken}");
    // The outline stays where and as it was drawn: the corner is still cut, and the shape is plain.
    let image = render(&dir, &file);
    assert_eq!(
        pixel(&image, 50, 50),
        [255, 0, 0, 255],
        "the middle is filled"
    );
    assert_eq!(
        pixel(&image, 11, 11),
        [255, 255, 255, 255],
        "the corner is still cut"
    );
    let refused = json_error(&["primitive", "show", &file, "--at", "0"]);
    assert!(
        refused.contains("not a Rectangle or Oval Primitive"),
        "{refused}"
    );
    let again = json_error(&["primitive", "break-apart", &file, "--at", "0"]);
    assert!(
        again.contains("not a Rectangle or Oval Primitive"),
        "{again}"
    );
}
