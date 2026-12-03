//! `flare draw pen|oval|polystar`: the Pen, Oval and PolyStar tools on the command line. The
//! shapes are tested in `flare_tools::shape_tools`; here the flags, the report, a rendered pixel
//! and the refusals.

use super::*;

fn project(dir: &tempfile::TempDir) -> String {
    let file = path(dir.path());
    json(&["new", &file, "--width", "100", "--height", "100"]);
    file
}

fn render(dir: &tempfile::TempDir, file: &str) -> (Vec<u8>, u32, u32) {
    let out = dir.path().join("frame.png").to_string_lossy().into_owned();
    json(&["export", file, &out]);
    read_png(&out)
}

fn elements(file: &str) -> u64 {
    json(&["info", file])["scenes"][0]["layers"][0]["elements"]
        .as_u64()
        .unwrap_or(0)
}

#[test]
fn an_oval_is_one_filled_drawing_object_that_renders_and_reports_its_style() {
    let dir = tempfile::tempdir().expect("dir");
    let file = project(&dir);
    let drawn = json(&[
        "draw",
        "oval",
        &file,
        "--rect",
        "10",
        "10",
        "80",
        "40",
        "--color",
        "FF0000",
        "--stroke",
        "0000FF",
        "--stroke-style",
        "dashed",
    ]);
    assert_eq!(drawn["shape"], "oval", "{drawn}");
    assert_eq!(drawn["stroke_style"], "dashed");
    assert_eq!(drawn["object_drawing"], true);
    assert_eq!(elements(&file), 1);
    let image = render(&dir, &file);
    assert_eq!(pixel(&image, 50, 30), [255, 0, 0, 255], "inside");
    assert_eq!(
        pixel(&image, 12, 12),
        [255, 255, 255, 255],
        "the corner of the box is outside"
    );
}

#[test]
fn a_polystar_is_a_polygon_or_with_inner_a_star() {
    let dir = tempfile::tempdir().expect("dir");
    let file = project(&dir);
    let polygon = json(&[
        "draw", "polystar", &file, "--center", "50", "50", "--radius", "40", "--sides", "6",
        "--color", "00FF00",
    ]);
    assert_eq!(
        (polygon["shape"].as_str(), polygon["sides"].as_u64()),
        (Some("polygon"), Some(6))
    );
    assert_eq!(
        polygon["stroke_style"],
        Value::Null,
        "no outline, no stroke style"
    );
    let star = json(&[
        "draw",
        "polystar",
        &file,
        "--center",
        "50",
        "50",
        "--radius",
        "20",
        "--inner",
        "0.4",
        "--rotation",
        "-15",
        "--color",
        "FF0000",
    ]);
    assert_eq!(star["shape"], "star", "{star}");
    assert_eq!(star["object_drawing"], true);
    let merged = json(&[
        "draw", "oval", &file, "--rect", "0", "0", "5", "5", "--merge",
    ]);
    assert_eq!(merged["object_drawing"], false, "--merge is Merge Drawing");
    let image = render(&dir, &file);
    assert_eq!(
        pixel(&image, 50, 50),
        [255, 0, 0, 255],
        "the star is on the hexagon"
    );
    assert_eq!(
        pixel(&image, 50, 15),
        [0, 255, 0, 255],
        "the hexagon outside the star"
    );
}

#[test]
fn a_closed_pen_path_fills_and_an_open_one_is_a_line_that_takes_its_color() {
    let dir = tempfile::tempdir().expect("dir");
    let file = project(&dir);
    let closed = json(&[
        "draw", "pen", &file, "--point", "10", "10", "--point", "90", "10", "--point", "50", "90",
        "--closed", "--color", "FF0000",
    ]);
    assert_eq!(
        (closed["shape"].as_str(), closed["closed"].as_bool()),
        (Some("pen"), Some(true))
    );
    let line = json(&[
        "draw",
        "pen",
        &file,
        "--point",
        "5",
        "95",
        "--point",
        "95",
        "95",
        "--handle",
        "0,40,60",
        "--color",
        "0000FF",
        "--stroke-width",
        "6",
    ]);
    assert_eq!(line["closed"], false, "{line}");
    assert_eq!(line["stroke_style"], "solid", "an open path is stroked");
    assert_eq!(elements(&file), 2);
    let image = render(&dir, &file);
    assert_eq!(pixel(&image, 50, 30), [255, 0, 0, 255]);
}

#[test]
fn bad_shapes_are_refused_and_the_project_is_untouched() {
    let dir = tempfile::tempdir().expect("dir");
    let file = project(&dir);
    let before = std::fs::read(&file).expect("read");
    let cases: [(&[&str], &str); 7] = [
        (
            &["oval", "--rect", "0", "0", "0", "5"],
            "width and a height",
        ),
        (&["oval", "--rect", "0", "0", "NaN", "5"], "finite"),
        (
            &[
                "polystar", "--center", "5", "5", "--radius", "9", "--sides", "2",
            ],
            "sides",
        ),
        (
            &["polystar", "--center", "5", "5", "--radius", "0"],
            "radius",
        ),
        (
            &[
                "polystar", "--center", "5", "5", "--radius", "9", "--inner", "1.5",
            ],
            "inner",
        ),
        (&["pen", "--point", "1", "1"], "at least two"),
        (
            &[
                "pen", "--point", "1", "1", "--point", "9", "9", "--stroke", "000000", "--handle",
                "7,1,1",
            ],
            "belongs to a point",
        ),
    ];
    for (args, said) in cases {
        let mut all = vec!["draw", args[0], file.as_str()];
        all.extend(&args[1..]);
        let result = run(&all);
        assert!(!result.status.success(), "{args:?}");
        let text = String::from_utf8_lossy(&result.stderr);
        assert!(text.contains(said), "{args:?}: {text}");
    }
    let bad_style = run(&[
        "draw",
        "oval",
        &file,
        "--rect",
        "0",
        "0",
        "9",
        "9",
        "--stroke",
        "000000",
        "--stroke-style",
        "wavy",
    ]);
    assert!(!bad_style.status.success());
    let style_alone = run(&[
        "draw",
        "oval",
        &file,
        "--rect",
        "0",
        "0",
        "9",
        "9",
        "--stroke-style",
        "dashed",
    ]);
    assert!(!style_alone.status.success(), "a style needs a stroke");
    let handle = run(&[
        "draw", "pen", &file, "--point", "1", "1", "--point", "9", "9", "--handle", "x",
    ]);
    assert!(!handle.status.success());
    let no_layer = run(&[
        "draw",
        "oval",
        &file,
        "--rect",
        "0",
        "0",
        "9",
        "9",
        "--layer",
        "00000000-0000-0000-0000-000000000001",
    ]);
    assert!(!no_layer.status.success());
    assert_eq!(std::fs::read(&file).expect("read"), before);
}
