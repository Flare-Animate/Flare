use super::*;
use crate::records::MODEL_SCHEMA_VERSION;
use flare_document::ModelAsset;
use flare_mannequin::CustomModel;

fn pyramid() -> Vec<u8> {
    let obj = "v 0 0 0\nv 2 0 0\nv 2 0 2\nv 0 0 2\nv 1 3 1\n\
               f 1 2 5\nf 2 3 5\nf 3 4 5\nf 4 1 5\nf 1 4 3 2\n";
    CustomModel::from_file(obj.as_bytes())
        .expect("a model")
        .to_bytes()
}

fn modeled() -> Document {
    sample()
        .with_model_assets(vec![ModelAsset::new("Hero", pyramid()).expect("asset")])
        .expect("models")
}

#[test]
fn models_survive_save_and_open_and_select_schema_nine() {
    let document = modeled();
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("model.flare");
    save(&document, &path).expect("save");
    let loaded = load(&path).expect("load");
    assert_eq!(loaded, document);
    assert_eq!(loaded.model_assets()[0].name(), "Hero");
    let parts = to_parts(&document, &mut NativeZstd::new().expect("zstd")).expect("parts");
    assert_eq!(parts.schema_version(), MODEL_SCHEMA_VERSION);
    assert!(
        rows(&path).iter().any(|r| r.kind == "model"),
        "one model record"
    );
}

#[test]
fn a_model_record_that_is_not_a_model_or_is_cut_short_is_corrupt() {
    let good = wire::model::frame(&ModelAsset::new("Hero", pyramid()).expect("asset"));
    assert!(wire::model::unframe(&good).is_ok());
    for raw in [
        Vec::new(),
        vec![9],
        good[..good.len() - 1].to_vec(),
        good[..4].to_vec(),
        [&good[..6], b"junk"].concat(),
    ] {
        assert!(
            matches!(wire::model::unframe(&raw), Err(StorageError::Corrupt(_))),
            "{} bytes",
            raw.len()
        );
    }
    let mut bad_name = good;
    bad_name[2] = 0xff;
    assert!(wire::model::unframe(&bad_name).is_err());
}
