//! The mannequin's own models through the MCP server: bringing one in from the export directory,
//! listing, wearing and removing it. The reading is tested in `flare_mannequin` and the storing
//! in `flare_editor::model_library`; here the arguments, the files and the refusals.
#![allow(clippy::expect_used)]

mod common;

use common::{Fixture, fixture};
use serde_json::json;

const PYRAMID: &str = "v 0 0 0\nv 1 0 0\nv 1 0 1\nv 0 0 1\nv 0.5 4 0.5\n\
                       f 1 2 5\nf 2 3 5\nf 3 4 5\nf 4 1 5\nf 1 4 3 2\n";

fn put(f: &Fixture, name: &str, bytes: &[u8]) {
    let dir = f.dir.path().join("exports");
    std::fs::create_dir_all(&dir).expect("dir");
    std::fs::write(dir.join(name), bytes).expect("write");
}

#[tokio::test]
async fn a_model_is_imported_listed_worn_and_removed_in_single_undo_steps() {
    let f = fixture(true, true).await;
    put(&f, "spire.obj", PYRAMID.as_bytes());
    let before = f.revision().await;
    let stored = f
        .ok("import_mannequin_model", json!({ "source": "spire.obj" }))
        .await;
    assert_eq!(stored["model"], "spire", "{stored}");
    assert_eq!(stored["triangles"], 6);
    assert!(stored["revision"].as_u64().expect("revision") > before);
    let listed = f.ok("list_mannequin_models", json!({})).await;
    assert_eq!(listed["models"][0]["vertices"], 5, "{listed}");

    let plain = f
        .ok(
            "picture_mannequin",
            json!({ "name": "plain", "width": 120, "height": 160 }),
        )
        .await;
    let worn = f
        .ok(
            "picture_mannequin",
            json!({ "name": "worn", "width": 120, "height": 160, "model": "spire" }),
        )
        .await;
    let bytes =
        |v: &serde_json::Value| std::fs::read(v["path"].as_str().expect("path")).expect("read");
    assert_ne!(bytes(&plain), bytes(&worn), "the model is drawn");

    let layers = f.ok("get_info", json!({})).await["scenes"][0]["layers"]
        .as_array()
        .map(Vec::len);
    f.ok(
        "place_mannequin",
        json!({ "model": "spire", "name": "Worn" }),
    )
    .await;
    let after = f.ok("get_info", json!({})).await["scenes"][0]["layers"]
        .as_array()
        .map(Vec::len);
    assert_eq!(after, layers.map(|n| n + 1));

    f.ok("remove_mannequin_model", json!({ "name": "spire" }))
        .await;
    assert_eq!(
        f.ok("list_mannequin_models", json!({})).await["models"]
            .as_array()
            .map(Vec::len),
        Some(0)
    );
    f.ok("undo", json!({})).await;
    assert_eq!(
        f.ok("list_mannequin_models", json!({})).await["models"]
            .as_array()
            .map(Vec::len),
        Some(1),
        "one undo brings it back"
    );
}

#[tokio::test]
async fn bad_models_and_names_are_refused_and_change_nothing() {
    let f = fixture(true, true).await;
    put(&f, "flat.obj", b"v 0 0 0\nv 1 0 0\nv 1 0 1\nf 1 2 3\n");
    put(&f, "broken.obj", b"v 0 0 0\nv 1 1 1\nv 1 0 1\nf 1 2 9\n");
    put(&f, "fine.obj", PYRAMID.as_bytes());
    let revision = f.revision().await;
    for (tool, args) in [
        ("import_mannequin_model", json!({ "source": "flat.obj" })),
        ("import_mannequin_model", json!({ "source": "broken.obj" })),
        ("import_mannequin_model", json!({ "source": "missing.obj" })),
        ("import_mannequin_model", json!({ "source": "../p.flare" })),
        (
            "import_mannequin_model",
            json!({ "source": "fine.obj", "name": " " }),
        ),
        ("remove_mannequin_model", json!({ "name": "nobody" })),
        ("place_mannequin", json!({ "model": "nobody" })),
        (
            "picture_mannequin",
            json!({ "model": "nobody", "name": "x" }),
        ),
    ] {
        let (failed, message) = f.tool(tool, args.clone()).await;
        assert!(failed, "{tool} {args}: {message}");
    }
    assert_eq!(f.revision().await, revision);
}

#[tokio::test]
async fn a_read_only_server_lists_but_does_not_import_or_remove() {
    let f = fixture(false, true).await;
    put(&f, "fine.obj", PYRAMID.as_bytes());
    assert_eq!(
        f.ok("list_mannequin_models", json!({})).await["models"]
            .as_array()
            .map(Vec::len),
        Some(0)
    );
    for (tool, args) in [
        ("import_mannequin_model", json!({ "source": "fine.obj" })),
        ("remove_mannequin_model", json!({ "name": "fine" })),
    ] {
        let (failed, _) = f.tool(tool, args).await;
        assert!(failed, "{tool}");
    }
}
