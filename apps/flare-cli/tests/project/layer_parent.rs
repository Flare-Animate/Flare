//! `flare parent`: a hand layer follows the instance on an arm layer, tween included.

use super::*;

#[test]
fn a_layer_that_follows_another_moves_with_its_instance_and_can_be_let_go() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    json(&["new", &file, "--width", "100", "--height", "100"]);
    let symbol = json(&[
        "add-symbol",
        &file,
        "Square",
        "--rect",
        "0",
        "0",
        "20",
        "20",
        "--color",
        "FF0000",
    ])["symbol"]
        .as_str()
        .expect("id")
        .to_owned();
    // The arm slides 50 to the right from frame 0 to frame 4.
    json(&["place", &file, &symbol, "--duration", "4", "--tween"]);
    json(&["place", &file, &symbol, "--start", "4", "--x", "50"]);
    let hand = json(&["add-layer", &file, "Hand"])["layer"]
        .as_str()
        .expect("id")
        .to_owned();
    json(&[
        "place",
        &file,
        &symbol,
        "--layer",
        &hand,
        "--duration",
        "5",
        "--y",
        "60",
    ]);
    let info = json(&["info", &file]);
    let layers = info["scenes"][0]["layers"]
        .as_array()
        .expect("layers")
        .clone();
    let arm = layers
        .iter()
        .filter_map(|l| l["id"].as_str())
        .find(|id| *id != hand)
        .expect("arm id")
        .to_owned();

    let at_four = |name: &str| {
        let out = dir.path().join(name).to_string_lossy().into_owned();
        json(&["export", &file, &out, "--frame", "4"]);
        read_png(&out)
    };
    assert_eq!(pixel(&at_four("before.png"), 10, 70), [255, 0, 0, 255]);

    let linked = json(&["parent", &file, "--layer", &hand, "--to", &arm]);
    assert_eq!(linked["changed"], true);
    let info = json(&["info", &file]);
    let follows: Vec<_> = info["scenes"][0]["layers"]
        .as_array()
        .expect("layers")
        .iter()
        .map(|l| l["follows"].clone())
        .collect();
    assert!(follows.contains(&serde_json::json!(arm)), "{follows:?}");
    let moved = at_four("linked.png");
    assert_eq!(
        pixel(&moved, 60, 70),
        [255, 0, 0, 255],
        "the hand came along"
    );
    assert_eq!(pixel(&moved, 10, 70)[1], 255, "and left its old place");

    // A layer cannot follow one that follows it.
    let refused = run(&["parent", &file, "--layer", &arm, "--to", &hand]);
    assert!(!refused.status.success());

    json(&["parent", &file, "--layer", &hand, "--none"]);
    assert_eq!(pixel(&at_four("free.png"), 10, 70), [255, 0, 0, 255]);
}
