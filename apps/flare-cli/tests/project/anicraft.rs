//! AniCraft documents through the command line: a `.anicraft` imports as a project by its
//! extension, and a file from a newer AniCraft is refused and leaves no project behind.

use super::*;
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../crates/io/flare-import/tests/fixtures/anicraft")
        .join(name)
}

#[test]
fn an_anicraft_document_imports_by_its_extension() {
    let dir = tempfile::tempdir().expect("dir");
    let source = dir
        .path()
        .join("basic.anicraft")
        .to_string_lossy()
        .into_owned();
    std::fs::copy(fixture("basic.anicraft"), &source).expect("copy");
    let project = dir.path().join("p.flare").to_string_lossy().into_owned();
    let report = json(&["import", &source, &project]);
    assert_eq!(report["scenes"].as_u64(), Some(1), "{report}");
    assert!(Path::new(&project).exists());
}

#[test]
fn a_newer_anicraft_document_is_refused_and_leaves_no_project() {
    let dir = tempfile::tempdir().expect("dir");
    let source = dir.path().join("future.anicraft");
    std::fs::copy(fixture("future.anicraft"), &source).expect("copy");
    let project = dir.path().join("p.flare");
    let output = run(&[
        "import",
        &source.to_string_lossy(),
        &project.to_string_lossy(),
    ]);
    assert!(!output.status.success());
    assert!(!project.exists());
}
