//! File > Import > Import to Stage and Import to Library: a Flash movie (or anything else Flare
//! imports) read off the UI thread and brought into the open document by
//! `flare_editor::import_into`, as one undo step.

use std::path::Path;

use flare_editor::import_into::{Destination, import_into};

use super::*;

/// The endings Import to Stage and Import to Library offer: Flash movies, compiled clips and
/// documents, and the pictures and videos the Library takes (`media_kind`).
pub const IMPORT_INTO_EXTENSIONS: [&str; 35] = [
    "swf", "spl", "swt", "swc", "fla", // Flash
    "png", "jpg", "jpeg", "gif", "bmp", "tga", "tif", "tiff", "webp", "qoi", "pnm", "pbm", "pgm",
    "pam", "ico", "hdr", "exr", "dds", // pictures
    "mp4", "mov", "avi", "mkv", "webm", "mpeg", "mpg", "flv", // videos
    "wav", "mp3", "ogg", "flac", // sounds
];

/// The largest file a browser reads whole to import; the desktop app reads from the disk under
/// the importers' own limits.
pub const MAX_IMPORT_INTO_BYTES: usize = 256 * 1024 * 1024;

impl Workspace {
    /// File > Import > Import to Stage and Import to Library: a picture, a video or a sound goes
    /// to the Library (and, `to_stage`, on a new layer at the playhead); anything else is read as
    /// a Flash movie or document.
    pub fn import_file(&mut self, path: &Path, to_stage: bool) {
        if !self.import_media(path, to_stage) {
            self.import_into_document(path, to_stage);
        }
    }

    /// [`Self::import_file`] for a file already in memory, as a browser's picker gives it. A
    /// video needs ffmpeg, which a browser does not have, so it is refused by name.
    pub fn import_file_bytes(&mut self, name: &str, bytes: Vec<u8>, to_stage: bool) {
        match super::media_kind(name) {
            Some(super::MediaKind::Image) => self.import_image_bytes(name, bytes, to_stage),
            Some(super::MediaKind::Video) => self.report(tr!(self, "video-browser")),
            Some(super::MediaKind::Audio) => {
                self.audio.to_library = !to_stage;
                self.import_sound_bytes(name, bytes);
            }
            None => self.import_into_document_bytes(name, bytes, to_stage),
        }
    }

    /// Reads `path` and brings it into this document: onto a new layer at the playhead when
    /// `to_stage`, else into the library only.
    pub fn import_into_document(&mut self, path: &Path, to_stage: bool) {
        let id = self.background.next_id();
        self.importing_into = Some((id, to_stage));
        self.background.submit_io(flare_runtime::IoJob::Import {
            id,
            path: path.to_owned(),
        });
        self.settle_inline();
    }

    /// Like [`Self::import_into_document`] for a file already in memory, named `name` (a
    /// browser has no path to read).
    pub fn import_into_document_bytes(&mut self, name: &str, bytes: Vec<u8>, to_stage: bool) {
        let id = self.background.next_id();
        self.importing_into = Some((id, to_stage));
        self.background
            .submit_io(flare_runtime::IoJob::ImportBytes {
                id,
                name: name.to_owned(),
                bytes,
            });
        self.settle_inline();
    }

    /// The read file, `result`, brought in; false when it was not this import's.
    pub(super) fn finish_import_into(
        &mut self,
        id: u64,
        path: &Path,
        result: Result<(Document, Vec<String>), String>,
    ) -> bool {
        let Some((wanted, to_stage)) = self.importing_into else {
            return false;
        };
        if wanted != id {
            return false;
        }
        self.importing_into = None;
        let shown = path.display().to_string();
        let cannot = |ws: &Self, reason: &str| {
            tr!(
                ws,
                "msg-cannot-import",
                &[("path", &shown), ("reason", reason)]
            )
        };
        let (source, mut notes) = match result {
            Ok(read) => read,
            Err(error) => {
                let text = cannot(self, &error);
                self.report(text);
                return true;
            }
        };
        let destination = match (to_stage, self.scene_id()) {
            (true, Some(scene)) => Destination::Stage {
                scene,
                frame: self.frame,
            },
            (true, None) => {
                let text = cannot(self, "there is no scene to place it in");
                self.report(text);
                return true;
            }
            (false, _) => Destination::Library,
        };
        let name = path.file_stem().map_or_else(
            || "Imported".to_owned(),
            |s| s.to_string_lossy().into_owned(),
        );
        match import_into(self.document(), &source, &name, destination) {
            Ok(done) => {
                self.run_batch(done.commands, "import the file");
                if let Some(layer) = done.layer
                    && self.layer(layer).is_some()
                {
                    self.select_layer(layer);
                }
                self.validate_selection();
                notes.extend(done.notes.iter().map(ToString::to_string));
                let count = notes.len();
                for note in notes {
                    self.log.push(note);
                }
                let text = tr_n!(self, "msg-imported", count, &[("path", &shown)]);
                self.report(text);
            }
            Err(refusal) => {
                let text = cannot(self, &refusal.to_string());
                self.report(text);
            }
        }
        true
    }
}
