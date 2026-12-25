use super::*;

fn font(dir: &Path, name: &str, bytes: &[u8]) -> String {
    let file = dir.join(name);
    std::fs::write(&file, bytes).expect("write font");
    file.to_string_lossy().into_owned()
}

fn hack(dir: &Path) -> String {
    font(dir, "Hack.ttf", epaint_default_fonts::HACK_REGULAR)
}

fn failed(args: &[&str]) -> String {
    let output = run(args);
    assert!(!output.status.success(), "{args:?} should be refused");
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn text_is_found_with_options_and_replaced_one_step() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    let hack = hack(dir.path());
    json(&["new", &file]);
    json(&[
        "add-text",
        &file,
        "Hello World",
        "--family",
        "Hack",
        "--font-file",
        &hack,
    ]);

    let found = json(&["find", &file, "--kind", "text", "--query", "hello"]);
    assert_eq!(found["count"], 1);
    assert_eq!(found["truncated"], false);
    assert_eq!(found["hits"][0]["field"], "text");
    assert_eq!(found["hits"][0]["found"], "Hello");
    assert_eq!(found["hits"][0]["context"], "Hello World");
    assert_eq!(found["hits"][0]["layer_name"], "Layer 1");
    assert_eq!(found["hits"][0]["at"]["kind"], "scene");
    assert_eq!(found["hits"][0]["at"]["index"], 0);
    assert_eq!(found["hits"][0]["frame"], 0);
    assert_eq!(found["hits"][0]["element"], 0);

    let case = json(&[
        "find",
        &file,
        "--kind",
        "text",
        "--query",
        "hello",
        "--match-case",
    ]);
    assert_eq!(case["count"], 0);
    let word = json(&[
        "find",
        &file,
        "--kind",
        "text",
        "--query",
        "Hell",
        "--whole-word",
    ]);
    assert_eq!(word["count"], 0);
    let regex = json(&[
        "find", &file, "--kind", "text", "--query", "H(el+)o", "--regex",
    ]);
    assert_eq!(regex["count"], 1);
    assert_eq!(regex["hits"][0]["found"], "Hello");

    let replaced = json(&[
        "find",
        &file,
        "--kind",
        "text",
        "--query",
        "World",
        "--replace",
        "There",
        "--font-file",
        &hack,
    ]);
    assert_eq!(replaced["changed"], true);
    assert_eq!(replaced["replaced"], 1);
    assert_eq!(replaced["skipped"], 0);
    assert_eq!(
        json(&["find", &file, "--kind", "text", "--query", "There"])["count"],
        1
    );
    assert_eq!(
        json(&["find", &file, "--kind", "text", "--query", "World"])["count"],
        0
    );

    // One match of two, chosen by index, becomes one change.
    let second_dir = dir.path().join("second");
    std::fs::create_dir_all(&second_dir).expect("dir");
    let file2 = path(&second_dir);
    json(&["new", &file2]);
    json(&[
        "add-text",
        &file2,
        "foo foo",
        "--family",
        "Hack",
        "--font-file",
        &hack,
    ]);
    let hits = json(&["find", &file2, "--kind", "text", "--query", "foo"]);
    assert_eq!(hits["count"], 2);
    let one = json(&[
        "find",
        &file2,
        "--kind",
        "text",
        "--query",
        "foo",
        "--replace",
        "bar",
        "--only",
        "1",
        "--font-file",
        &hack,
    ]);
    assert_eq!(one["replaced"], 1);
    let left = json(&["find", &file2, "--kind", "text", "--query", "bar"]);
    assert_eq!(left["count"], 1);
    assert_eq!(left["hits"][0]["start"], 4);
    assert_eq!(
        json(&["find", &file2, "--kind", "text", "--query", "foo"])["count"],
        1
    );
}

#[test]
fn layer_names_fonts_colors_and_symbols_are_found_and_replaced() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    let hack = hack(dir.path());
    json(&["new", &file]);
    json(&[
        "add-text",
        &file,
        "Title",
        "--family",
        "Hack",
        "--font-file",
        &hack,
    ]);
    let renamed = json(&[
        "find",
        &file,
        "--kind",
        "text",
        "--query",
        "Layer",
        "--replace",
        "Row",
        "--font-file",
        &hack,
    ]);
    assert_eq!(renamed["replaced"], 1);
    assert_eq!(
        json(&["info", &file])["scenes"][0]["layers"][0]["name"],
        "Row 1"
    );

    let fonts = json(&["find", &file, "--kind", "font", "--query", "hack"]);
    assert_eq!(fonts["count"], 1);
    assert_eq!(fonts["hits"][0]["field"], "font");
    assert_eq!(fonts["hits"][0]["found"], "Hack");
    let font_replaced = json(&[
        "find",
        &file,
        "--kind",
        "font",
        "--query",
        "Hack",
        "--replace",
        "Hack",
        "--font-file",
        &hack,
    ]);
    assert_eq!(font_replaced["replaced"], 1);

    let layer = json(&["add-layer", &file, "Color"])["layer"]
        .as_str()
        .expect("layer id")
        .to_owned();
    json(&[
        "draw-rect",
        &file,
        "--rect",
        "0",
        "0",
        "20",
        "20",
        "--color",
        "FF0000",
        "--stroke",
        "00FF00",
        "--layer",
        &layer,
    ]);
    let red = json(&["find", &file, "--kind", "color", "--query", "#ff0000ff"]);
    assert_eq!(red["count"], 1);
    assert_eq!(red["hits"][0]["field"], "fill");
    let green = json(&["find", &file, "--kind", "color", "--query", "00ff00"]);
    assert_eq!(green["count"], 1);
    assert_eq!(green["hits"][0]["field"], "stroke");
    let recoloured = json(&[
        "find",
        &file,
        "--kind",
        "color",
        "--query",
        "ff0000",
        "--replace",
        "0000ff",
        "--scope",
        "document",
    ]);
    assert_eq!(recoloured["replaced"], 1);
    assert_eq!(
        json(&["find", &file, "--kind", "color", "--query", "ff0000"])["count"],
        0
    );
    let blue = json(&["find", &file, "--kind", "color", "--query", "0000ff"]);
    assert_eq!(blue["count"], 1);
    assert_eq!(blue["hits"][0]["found"], "#0000ff");

    let first = json(&["add-symbol", &file, "First"])["symbol"]
        .as_str()
        .expect("symbol id")
        .to_owned();
    let second = json(&["add-symbol", &file, "Second"])["symbol"]
        .as_str()
        .expect("symbol id")
        .to_owned();
    json(&["place", &file, &first, "--start", "3"]);
    let found = json(&["find", &file, "--kind", "symbol", "--query", "First"]);
    assert_eq!(found["count"], 1);
    assert_eq!(found["hits"][0]["field"], "instance");
    assert_eq!(found["hits"][0]["found"], "First");
    let swapped = json(&[
        "find",
        &file,
        "--kind",
        "symbol",
        "--query",
        &first,
        "--replace",
        &second,
    ]);
    assert_eq!(swapped["replaced"], 1);
    assert_eq!(
        json(&["find", &file, "--kind", "symbol", "--query", &first])["count"],
        0
    );
    let now = json(&["find", &file, "--kind", "symbol", "--query", "Second"]);
    assert_eq!(now["count"], 1);
    assert_eq!(now["hits"][0]["found"], "Second");
}

#[test]
fn bad_queries_leave_the_project_untouched() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    json(&["new", &file]);
    json(&["draw-rect", &file, "--rect", "0", "0", "10", "10"]);
    let before = std::fs::read(&file).expect("read");

    let bad = failed(&["find", &file, "--kind", "text", "--query", "(", "--regex"]);
    assert!(bad.contains("pattern"), "{bad}");
    assert!(failed(&["find", &file, "--kind", "nope", "--query", "x"]).contains("kind"));
    assert!(
        failed(&[
            "find", &file, "--kind", "text", "--query", "x", "--only", "0"
        ])
        .contains("--replace")
    );
    assert!(failed(&["find", &file, "--kind", "symbol", "--query", "missing"]).contains("symbol"));
    let nothing = failed(&[
        "find",
        &file,
        "--kind",
        "text",
        "--query",
        "zzz",
        "--replace",
        "x",
    ]);
    assert!(nothing.contains("nothing matches"), "{nothing}");
    assert_eq!(
        std::fs::read(&file).expect("read"),
        before,
        "nothing was written"
    );
}
