//! Every number field works out a sum typed into it (`1280/2`), because each is made with
//! `flare_ui::number_field`. A field made with egui's own `DragValue::new` would not, so none is.

use std::path::Path;

/// Every `.rs` file under `dir`, read.
fn sources(dir: &Path, out: &mut Vec<(String, String)>) {
    let entries = std::fs::read_dir(dir).expect("read the sources");
    for entry in entries {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let text = std::fs::read_to_string(&path).expect("read a source");
            out.push((path.display().to_string(), text));
        }
    }
}

#[test]
fn every_number_field_takes_arithmetic() {
    let mut files = Vec::new();
    for crate_dir in [".", "../flare-ui"] {
        sources(
            &Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(crate_dir)
                .join("src"),
            &mut files,
        );
    }
    assert!(files.len() > 100, "the sources were found");
    // Written in two pieces so this file does not find itself.
    let plain = ["DragValue", "::new("].concat();
    let offenders: Vec<&str> = files
        .iter()
        .filter(|(path, text)| text.contains(&plain) && !path.ends_with("number_field.rs"))
        .map(|(path, _)| path.as_str())
        .collect();
    assert!(
        offenders.is_empty(),
        "use flare_ui::number_field: {offenders:?}"
    );
    assert_eq!(flare_ui::parse_number("1280/2"), Some(640.0));
}
