//! `flare mannequin import|models|remove-model` and the model the figure wears: the library
//! is tested in `flare_mannequin` and `flare_editor::model_library`; here the files, the flags,
//! the report and the refusals.

use super::*;

/// A tall, thin pyramid: nothing like the built-in body.
const PYRAMID: &str = "v 0 0 0\nv 1 0 0\nv 1 0 1\nv 0 0 1\nv 0.5 4 0.5\n\
                       f 1 2 5\nf 2 3 5\nf 3 4 5\nf 4 1 5\nf 1 4 3 2\n";

fn model_file(dir: &tempfile::TempDir, name: &str, text: &str) -> String {
    let file = dir.path().join(name);
    std::fs::write(&file, text).expect("write");
    file.to_string_lossy().into_owned()
}

#[test]
fn a_model_is_stored_listed_worn_and_taken_out() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    json(&["new", &file, "--width", "400", "--height", "400"]);
    let obj = model_file(&dir, "spire.obj", PYRAMID);
    let stored = json(&["mannequin", "import", &file, &obj]);
    assert_eq!(stored["model"], "spire", "named for the file: {stored}");
    assert_eq!(
        (stored["vertices"].as_u64(), stored["triangles"].as_u64()),
        (Some(5), Some(6))
    );
    let listed = json(&["mannequin", "models", &file]);
    assert_eq!(listed["models"][0]["model"], "spire", "{listed}");

    let common = [
        "--pose", "t_pose", "--yaw", "0", "--pitch", "0", "--fov", "0",
    ];
    let mut plain = vec!["mannequin", "place", &file, "--name", "Plain"];
    plain.extend(common);
    let built_in = json(&plain);
    let mut worn = vec![
        "mannequin",
        "place",
        &file,
        "--name",
        "Worn",
        "--model",
        "spire",
    ];
    worn.extend(common);
    let wearing = json(&worn);
    assert_ne!(
        built_in["bitmap"], wearing["bitmap"],
        "a spire is not the built-in body"
    );
    assert_eq!(
        json(&["info", &file])["scenes"][0]["layers"]
            .as_array()
            .map(Vec::len),
        Some(3)
    );

    // The same name again replaces it.
    let again = json(&["mannequin", "import", &file, &obj, "--name", "spire"]);
    assert_eq!(again["model"], "spire");
    assert_eq!(
        json(&["mannequin", "models", &file])["models"]
            .as_array()
            .map(Vec::len),
        Some(1)
    );

    let removed = json(&["mannequin", "remove-model", &file, "spire"]);
    assert_eq!(removed["removed"], "spire");
    assert_eq!(
        json(&["mannequin", "models", &file])["models"]
            .as_array()
            .map(Vec::len),
        Some(0)
    );
}

#[test]
fn a_picture_is_written_wearing_a_model_file() {
    let dir = tempfile::tempdir().expect("dir");
    let obj = model_file(&dir, "spire.obj", PYRAMID);
    let plain = dir.path().join("plain.png").to_string_lossy().into_owned();
    let worn = dir.path().join("worn.png").to_string_lossy().into_owned();
    json(&["mannequin", "picture", &plain]);
    let made = json(&["mannequin", "picture", &worn, "--model-file", &obj]);
    assert_eq!(made["width"], 600);
    assert_ne!(
        std::fs::read(&plain).expect("read"),
        std::fs::read(&worn).expect("read"),
        "the model is drawn"
    );
}

#[test]
fn bad_models_and_names_are_refused_and_the_project_is_untouched() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    json(&["new", &file]);
    let before = std::fs::read(&file).expect("read");
    let flat = model_file(&dir, "flat.obj", "v 0 0 0\nv 1 0 0\nv 1 0 1\nf 1 2 3\n");
    let broken = model_file(&dir, "broken.obj", "v 0 0 0\nv 1 1 1\nv 1 0 1\nf 1 2 9\n");
    let empty = model_file(&dir, "empty.glb", "");
    let fine = model_file(&dir, "fine.obj", PYRAMID);
    for (args, said) in [
        (vec!["import", &file, &flat], "no height"),
        (vec!["import", &file, &broken], "not there"),
        (vec!["import", &file, &empty], "no triangles"),
        (vec!["import", &file, "/nonexistent/m.obj"], "cannot read"),
        (vec!["import", &file, &fine, "--name", "  "], "name"),
        (vec!["remove-model", &file, "nobody"], "not in this project"),
        (
            vec!["place", &file, "--model", "nobody"],
            "not in this project",
        ),
    ] {
        let mut all = vec!["mannequin"];
        all.extend(args.iter().copied());
        let result = run(&all);
        assert!(!result.status.success(), "{args:?}");
        let text = String::from_utf8_lossy(&result.stderr);
        assert!(text.contains(said), "{args:?}: {text}");
    }
    let missing = run(&[
        "mannequin",
        "picture",
        "/tmp/never.png",
        "--model-file",
        "/nonexistent/m.obj",
    ]);
    assert!(!missing.status.success());
    assert_eq!(std::fs::read(&file).expect("read"), before);
}
