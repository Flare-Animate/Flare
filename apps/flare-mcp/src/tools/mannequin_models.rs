//! Models of the person's own for the mannequin to wear (glTF, GLB or OBJ): bringing one in from
//! the export directory, listing and taking them out. The reading and storing are
//! `flare_editor::model_library`, shared with the desktop app and the command line.

use flare_editor::model_library;
use flare_mannequin::MAX_MODEL_FILE_BYTES;
use rmcp::{handler::server::wrapper::Parameters, tool, tool_router};
use serde_json::{Value, json};

use crate::color::safe_name;
use crate::ops::apply;
use crate::params_mannequin::{ImportMannequinModel, RemoveMannequinModel};
use crate::server::{FlareServer, Outcome};

#[tool_router(router = mannequin_model_tools, vis = "pub(super)")]
impl FlareServer {
    #[tool(
        description = "Bring a model of your own (glTF, GLB with embedded buffers, or OBJ; triangles only, up to 8 MiB, 100000 vertices and triangles) from the configured export directory into the project, for the reference mannequin to wear in place of its built-in body: it is fitted to the figure's height, stands on the floor and follows the nearest bone when posed. Give `name` to name it (the file's name by default); one of the same name is replaced; a project holds up to 8. Pass the name as `model` to `place_mannequin` or `picture_mannequin`. One undo step (needs write access)."
    )]
    fn import_mannequin_model(
        &self,
        Parameters(args): Parameters<ImportMannequinModel>,
    ) -> Outcome {
        self.write(args.expected_revision, |state| {
            let dir = super::export::export_dir(state)?
                .canonicalize()
                .map_err(|e| format!("cannot resolve the export directory: {e}"))?;
            let file = safe_name(&args.source)?;
            let path = dir
                .join(file)
                .canonicalize()
                .map_err(|e| format!("cannot resolve {file} in the export directory: {e}"))?;
            if !path.starts_with(&dir) {
                return Err("the model must stay inside the export directory".to_owned());
            }
            let size = std::fs::metadata(&path)
                .map_err(|e| format!("cannot inspect {file}: {e}"))?
                .len();
            if size > MAX_MODEL_FILE_BYTES as u64 {
                return Err(format!(
                    "{file} is too large for a model: the most is {MAX_MODEL_FILE_BYTES} bytes"
                ));
            }
            let bytes = std::fs::read(&path).map_err(|e| format!("cannot read {file}: {e}"))?;
            let name = args.name.unwrap_or_else(|| {
                path.file_stem()
                    .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
            });
            let (command, stored) = model_library::import(state.session.document(), &name, &bytes)
                .map_err(|e| format!("cannot import {file}: {e}"))?;
            let mut out = apply(state, vec![command])?;
            out["model"] = json!(stored.name);
            out["vertices"] = json!(stored.vertices);
            out["triangles"] = json!(stored.triangles);
            out["bytes"] = json!(stored.bytes);
            Ok(out)
        })
    }

    #[tool(
        description = "List the mannequin models the project holds: each one's name, vertices, triangles and stored size."
    )]
    fn list_mannequin_models(&self) -> Outcome {
        self.read(|state| {
            let models: Vec<Value> = model_library::list(state.session.document())
                .into_iter()
                .map(|m| json!({ "model": m.name, "vertices": m.vertices, "triangles": m.triangles, "bytes": m.bytes }))
                .collect();
            Ok(json!({ "models": models }))
        })
    }

    #[tool(
        description = "Take a mannequin model out of the project by name. One undo step (needs write access)."
    )]
    fn remove_mannequin_model(
        &self,
        Parameters(args): Parameters<RemoveMannequinModel>,
    ) -> Outcome {
        self.write(args.expected_revision, |state| {
            let command = model_library::remove(state.session.document(), &args.name)
                .map_err(|e| e.to_string())?;
            let mut out = apply(state, vec![command])?;
            out["removed"] = json!(args.name.trim());
            Ok(out)
        })
    }
}
