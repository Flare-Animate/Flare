//! `flare brush`: the wiring of `flare_tools::brush::lay_strokes` to the command line. What a
//! stroke's outline is, is tested in the library; here the options, the strokes file, the saved
//! project, the picture it renders and the refusals.

use super::*;

fn stage(file: &str) {
    json(&["new", file]);
    json(&[
        "set-stage",
        file,
        "--width",
        "100",
        "--height",
        "60",
        "--background",
        "ffffff",
    ]);
}

fn element_count(file: &str) -> usize {
    let info = json(&["info", file]);
    info["scenes"][0]["layers"]
        .as_array()
        .expect("layers")
        .iter()
        .map(|l| l["elements"].as_u64().unwrap_or(0) as usize)
        .sum()
}

#[test]
fn a_stroke_along_points_is_painted_in_its_color() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    stage(&file);
    let out = json(&[
        "brush",
        &file,
        "--along",
        "10",
        "30",
        "--along",
        "50",
        "30",
        "--along",
        "90",
        "30",
        "--size",
        "10",
        "--color",
        "ff0000",
        "--stabilizer",
        "0",
    ]);
    assert_eq!(out["drawn"], 1);
    assert_eq!(out["skipped"], serde_json::json!([]));
    let png = dir.path().join("t.png").to_string_lossy().into_owned();
    json(&["export", &file, &png]);
    let image = read_png(&png);
    assert_eq!(pixel(&image, 50, 30), [255, 0, 0, 255]);
    assert_eq!(pixel(&image, 50, 10), [255, 255, 255, 255]);
    // Half the width is 5, so the paint stops short of 8 below the line.
    assert_eq!(pixel(&image, 50, 38), [255, 255, 255, 255]);
}

#[test]
fn light_pressure_paints_a_thinner_line() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    stage(&file);
    json(&[
        "brush",
        &file,
        "--along",
        "10",
        "30",
        "--along",
        "50",
        "30",
        "--along",
        "90",
        "30",
        "--pressure",
        "0.2",
        "0.2",
        "0.2",
        "--size",
        "20",
        "--stabilizer",
        "0",
    ]);
    let png = dir.path().join("t.png").to_string_lossy().into_owned();
    json(&["export", &file, &png]);
    let image = read_png(&png);
    assert_eq!(pixel(&image, 50, 30), [0, 0, 0, 255]);
    // At full pressure the line reaches 10 below its centre; at a light touch, nowhere near.
    assert_eq!(pixel(&image, 50, 37), [255, 255, 255, 255]);
}

#[test]
fn a_strokes_file_lays_every_stroke_in_one_go() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    stage(&file);
    let strokes = dir.path().join("strokes.json");
    std::fs::write(
        &strokes,
        "[[[10, 10], [90, 10]], [[10, 50, 0.5], [90, 50, 1.0]], [[5, 5], [5, 5]]]",
    )
    .expect("write");
    let out = json(&["brush", &file, "--strokes", &strokes.to_string_lossy()]);
    assert_eq!(out["drawn"], 2);
    assert_eq!(out["skipped"], serde_json::json!([2]));
    assert_eq!(element_count(&file), 2);
}

#[test]
fn refusals_name_the_problem_and_change_nothing() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    stage(&file);
    let before = std::fs::read(&file).expect("read");
    let strokes = dir.path().join("strokes.json");
    std::fs::write(&strokes, "[[[10, 10], [90]]]").expect("write");
    let cases: [(&[&str], &str); 8] = [
        (&["--along", "5", "5", "--along", "5", "5"], "draws nothing"),
        (
            &[
                "--along",
                "1",
                "1",
                "--along",
                "9",
                "9",
                "--profile",
                "airbrush",
            ],
            "no brush profile",
        ),
        (
            &["--along", "1", "1", "--along", "9", "9", "--size", "500"],
            "size must be",
        ),
        (
            &["--along", "1", "1", "--along", "9", "9", "--pressure", "1"],
            "one --pressure for each",
        ),
        (
            &["--strokes", &strokes.to_string_lossy()],
            "point 1 of stroke 0",
        ),
        (&[], "--along"),
        (
            &["--along", "1", "1", "--along", "9", "9", "--steady", "rope"],
            "no steadying is called",
        ),
        (
            &[
                "--along", "1", "1", "--along", "9", "9", "--guide", "ellipse",
            ],
            "takes 1 to 1 points",
        ),
    ];
    for (extra, message) in cases {
        let mut args = vec!["brush", file.as_str()];
        args.extend_from_slice(extra);
        let output = run(&args);
        assert!(!output.status.success(), "{extra:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(message), "{extra:?}: {stderr}");
    }
    assert_eq!(std::fs::read(&file).expect("read"), before);
}

#[test]
fn a_ruler_lays_a_wobbly_stroke_on_its_line() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    stage(&file);
    let along = [(10, 30), (30, 36), (50, 24), (70, 33), (90, 27)];
    let mut args = vec!["brush".to_owned(), file.clone()];
    for (x, y) in along {
        args.extend(["--along".to_owned(), x.to_string(), y.to_string()]);
    }
    args.extend(
        [
            "--size",
            "4",
            "--color",
            "ff0000",
            "--steady",
            "off",
            "--guide",
            "parallel",
            "--guide-angle",
            "0",
        ]
        .map(str::to_owned),
    );
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    assert_eq!(json(&args)["drawn"], 1);
    let png = dir.path().join("t.png").to_string_lossy().into_owned();
    json(&["export", &file, &png]);
    let image = read_png(&png);
    // Level through where it started, however the points wandered.
    assert_eq!(pixel(&image, 70, 30), [255, 0, 0, 255]);
    assert_eq!(pixel(&image, 50, 24), [255, 255, 255, 255]);
    assert_eq!(pixel(&image, 70, 34), [255, 255, 255, 255]);
}

/// A yellow merged square from 30 to 70 across, and a red stroke along y = 30 from `from` to 95
/// in `mode`, exported.
fn square_and_stroke(dir: &std::path::Path, mode: &str, from: &str) -> (Vec<u8>, u32, u32) {
    let file = path(dir);
    stage(&file);
    json(&[
        "draw-rect",
        &file,
        "--rect",
        "30",
        "10",
        "40",
        "40",
        "--color",
        "ffdc00",
        "--merge",
    ]);
    json(&[
        "brush",
        &file,
        "--along",
        from,
        "30",
        "--along",
        "95",
        "30",
        "--size",
        "10",
        "--color",
        "ff0000",
        "--stabilizer",
        "0",
        "--merge",
        "--mode",
        mode,
    ]);
    let png = dir.join("t.png").to_string_lossy().into_owned();
    json(&["export", &file, &png]);
    read_png(&png)
}

#[test]
fn mode_inside_paints_only_the_fill_the_stroke_starts_in_and_behind_only_around_it() {
    let dir = tempfile::tempdir().expect("dir");
    let image = square_and_stroke(dir.path(), "inside", "50");
    assert_eq!(pixel(&image, 50, 30), [255, 0, 0, 255]);
    assert_eq!(pixel(&image, 85, 30), [255, 255, 255, 255]);
    assert_eq!(pixel(&image, 50, 15), [255, 220, 0, 255]);

    let dir = tempfile::tempdir().expect("dir");
    let image = square_and_stroke(dir.path(), "behind", "5");
    assert_eq!(pixel(&image, 50, 30), [255, 220, 0, 255]);
    assert_eq!(pixel(&image, 15, 30), [255, 0, 0, 255]);
    assert_eq!(pixel(&image, 85, 30), [255, 0, 0, 255]);
}

#[test]
fn an_unknown_mode_is_refused() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    stage(&file);
    let out = run(&[
        "brush", &file, "--along", "10", "30", "--along", "90", "30", "--mode", "fills",
    ]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("no brush mode is called"));
}

#[test]
fn a_paint_brush_line_is_a_stroke_in_its_color_and_its_width_follows_the_pen() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    stage(&file);
    let out = json(&[
        "brush",
        &file,
        "--along",
        "10",
        "15",
        "--along",
        "50",
        "15",
        "--along",
        "90",
        "15",
        "--pressure",
        "1",
        "0.2",
        "0.2",
        "--size",
        "20",
        "--color",
        "ff0000",
        "--paint-brush",
        "--stabilizer",
        "0",
    ]);
    assert_eq!(out["drawn"], 1);
    assert_eq!(element_count(&file), 1);
    let png = dir.path().join("t.png").to_string_lossy().into_owned();
    json(&["export", &file, &png]);
    let image = read_png(&png);
    // A line of the paint colour, its width at full pressure at the left end (about 20 across)
    // and thin where the pen is light, on the right.
    assert_eq!(pixel(&image, 15, 15), [255, 0, 0, 255]);
    assert_eq!(pixel(&image, 15, 22), [255, 0, 0, 255]);
    assert_eq!(pixel(&image, 85, 15), [255, 0, 0, 255]);
    assert_eq!(pixel(&image, 85, 20), [255, 255, 255, 255]);
}

#[test]
fn the_paint_brush_has_no_modes_and_says_so() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    stage(&file);
    let out = run(&[
        "brush",
        &file,
        "--along",
        "10",
        "30",
        "--along",
        "90",
        "30",
        "--paint-brush",
        "--mode",
        "behind",
    ]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("no modes"));
}

/// The stderr of a command that must fail.
fn json_error(args: &[&str]) -> String {
    let output = run(args);
    assert!(!output.status.success(), "expected a refusal: {args:?}");
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn an_art_brush_lays_a_library_symbol_along_the_stroke_stretched_or_repeated() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    stage(&file);
    json(&[
        "add-symbol",
        &file,
        "Dash",
        "--rect",
        "-5",
        "-1",
        "10",
        "2",
        "--color",
        "0000FF",
    ]);
    let stretched = json(&[
        "brush", &file, "--along", "10", "30", "--along", "110", "30", "--size", "6", "--art",
        "Dash",
    ]);
    assert!(
        stretched["drawn"].as_u64().is_some_and(|n| n >= 1),
        "{stretched}"
    );
    let repeated = json(&[
        "brush",
        &file,
        "--along",
        "10",
        "60",
        "--along",
        "110",
        "60",
        "--size",
        "2",
        "--art",
        "Dash",
        "--art-kind",
        "pattern",
        "--spacing",
        "1",
    ]);
    assert!(
        repeated["drawn"].as_u64().is_some_and(|n| n >= 10),
        "eleven stations: {repeated}"
    );
    let refused = json_error(&[
        "brush", &file, "--along", "0", "0", "--along", "5", "0", "--art", "Nope",
    ]);
    assert!(refused.contains("no symbol named"), "{refused}");
}
