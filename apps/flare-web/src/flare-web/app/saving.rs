//! Saving the document as a download, and opening a `.flare` the person picked.

use crate::flare_file;

use super::WebApp;

impl WebApp {
    /// Save and Save As are a download: a page has no file to write back to. The person names it,
    /// and the ending picks the format as on the desktop: `.fla` (the default, as in Animate) is a
    /// Flash document Animate opens, `.flare` is Flare's own project (the page brings SQLite and
    /// zstd as WebAssembly for it, see `flare_file`). A folder cannot be downloaded, so `.xfl`
    /// is saved as a `.fla`, which holds the same files.
    pub(super) fn save_document(&mut self) {
        let Some(name) = self.prompt_file_name(self.last_name.as_deref().unwrap_or("project.fla"))
        else {
            return;
        };
        let (named, format) = flare_runtime::resolve_save_path(std::path::Path::new(&name));
        let named = if format == flare_runtime::FileFormat::Xfl {
            named.with_extension("fla")
        } else {
            named
        };
        let name = named.to_string_lossy().into_owned();
        let (document, _) = self.workspace.image_export();
        let saved = if format == flare_runtime::FileFormat::Flare {
            let bytes = flare_file::FlareFile::registered()
                .and_then(|library| library.write(&document))
                .map_err(|e| e.to_string());
            (bytes, None)
        } else {
            match flare_export::export_xfl(&document) {
                Ok(output) => (
                    flare_export::fla_bytes(&output).map_err(|e| e.to_string()),
                    Some(flare_runtime::summarize(&output)),
                ),
                Err(error) => (Err(error.to_string()), None),
            }
        };
        let (bytes, summary) = saved;
        let ok = bytes.is_ok();
        let mime = if summary.is_some() {
            "application/zip"
        } else {
            "application/octet-stream"
        };
        self.deliver(&name, mime, bytes);
        if ok {
            self.last_name = Some(name.clone());
            self.workspace.report_saved(&flare_runtime::Saved {
                path: named,
                format: if summary.is_some() {
                    flare_runtime::FileFormat::Fla
                } else {
                    flare_runtime::FileFormat::Flare
                },
                summary,
            });
        }
    }

    /// Opens a `.flare` the person picked, which the page reads itself.
    pub(super) fn open_flare(&mut self, name: &str, bytes: &[u8]) {
        let read = flare_file::FlareFile::registered().and_then(|library| library.read(bytes));
        match read {
            Ok(document) => self.workspace.open_loaded(name, document),
            Err(error) => self
                .workspace
                .report_message(&format!("Cannot open {name}: {error}")),
        }
    }
}
