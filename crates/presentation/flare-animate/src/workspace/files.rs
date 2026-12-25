//! Opening, saving and crash recovery.

use flare_document::Document;
use flare_runtime::{IoJob, Mode};
use std::path::{Path, PathBuf};

use super::*;

impl Workspace {
    // ---- file operations -------------------------------------------------------------

    /// Takes over what belongs to the person and the app rather than to a document: the tool,
    /// colors, settings, panel layout, the runtime's workers and what is playing. `from` is left
    /// with placeholders, so it should be dropped or parked, not used.
    pub(super) fn adopt_environment(&mut self, from: &mut Workspace) {
        self.tool = from.tool;
        self.paint.fill = from.paint.fill;
        self.paint.gradient_enabled = from.paint.gradient_enabled;
        self.paint.gradient_end = from.paint.gradient_end;
        self.paint.gradient_vertical = from.paint.gradient_vertical;
        self.paint.gradient_angle = from.paint.gradient_angle;
        self.paint.gradient_radial = from.paint.gradient_radial;
        self.paint.gradient_spread = from.paint.gradient_spread;
        self.paint.gradient_inner = from.paint.gradient_inner.clone();
        self.text.family = std::mem::take(&mut from.text.family);
        self.text.size = from.text.size;
        self.text.bold = from.text.bold;
        self.text.italic = from.text.italic;
        self.paint.stroke_enabled = from.paint.stroke_enabled;
        self.paint.stroke_color = from.paint.stroke_color;
        self.paint.stroke_width = from.paint.stroke_width;
        self.paint.stroke_cap = from.paint.stroke_cap;
        self.paint.stroke_join = from.paint.stroke_join;
        self.paint.stroke_style = from.paint.stroke_style;
        self.paint.symmetry = from.paint.symmetry;
        self.paint.straight_edge = from.paint.straight_edge;
        self.library.new_kind = from.library.new_kind;
        self.library.registration = from.library.registration;
        self.native_menu = from.native_menu;
        self.titlebar_inset = from.titlebar_inset;
        // The window's pen source writes to the feed it was given when the window opened, so
        // every document shown in that window must read the same one.
        self.pen_feed = from.pen_feed.clone();
        self.window_controls = from.window_controls;
        self.window_maximized = from.window_maximized;
        // A quit is the app's, not a document's: it goes on while the documents it asks about
        // come and go, and is taken so that a tab put away cannot bring it back later.
        self.quit_requested = std::mem::take(&mut from.quit_requested);
        self.recovery.dir = from.recovery.dir.take();
        self.apply_preferences(&from.preferences());
        self.panels = std::mem::take(&mut from.panels);
        self.onion = from.onion;
        // What was copied belongs to the window: it is pasted into whichever document is shown.
        self.clipboard = std::mem::take(&mut from.clipboard);
        self.clip_library = from.clip_library.take();
        self.frame_clipboard = from.frame_clipboard.take();
        self.frame_focus.frames_copied_last = from.frame_focus.frames_copied_last;
        // Whatever was playing belonged to the old project.
        self.audio.events = std::mem::take(&mut from.audio.events);
        self.audio.events.push(AudioEvent::Stop);
        // The workers belong to the app, not to a document; results of the old document's jobs
        // find nothing waiting for them and are dropped.
        self.background = std::mem::replace(&mut from.background, new_runtime());
    }

    /// Replaces the document being edited in its tab, keeping the person's environment.
    pub(super) fn install_document(&mut self, document: Document, path: Option<PathBuf>) {
        let mut fresh = Self::new(document, path);
        fresh.adopt_environment(self);
        fresh.parked = std::mem::take(&mut self.parked);
        fresh.position = self.position;
        *self = fresh;
    }

    /// Opens a project, refusing to replace unsaved work. The file is read off the UI thread.
    pub fn open(&mut self, path: &Path) {
        self.start_open(path, false);
    }

    /// Reads an XFL folder or a `.fla` into a new, unsaved project, in a new tab unless the current
    /// document is untouched. The file is read off the UI thread.
    pub fn import_project(&mut self, path: &Path) {
        let id = self.background.next_id();
        self.importing = Some(id);
        self.background.submit_io(IoJob::Import {
            id,
            path: path.to_owned(),
        });
        self.settle_inline();
    }

    /// Shows a project the front end has already read from a `.flare` itself: the browser reads
    /// the file with its own SQLite, since a page has no path for the workspace to open. It has no
    /// path to save back to either, so Save offers a download, as for a new project.
    pub fn open_loaded(&mut self, name: &str, document: Document) {
        if self.is_blank() {
            self.discard_recovery();
        }
        self.show_document(document, None);
        self.report(tr!(self, "msg-opened", &[("name", name)]));
    }

    /// Like [`Self::import_project`] for a `.fla` already in memory, named `name`.
    pub fn import_project_bytes(&mut self, name: &str, bytes: Vec<u8>) {
        let id = self.background.next_id();
        self.importing = Some(id);
        self.background.submit_io(IoJob::ImportBytes {
            id,
            name: name.to_owned(),
            bytes,
        });
        self.settle_inline();
    }

    /// Opens numbered pictures (name and bytes) as a new project with a keyframe each, decoded
    /// off the UI thread.
    pub fn import_image_sequence(&mut self, files: Vec<(String, Vec<u8>)>) {
        let id = self.background.next_id();
        self.importing = Some(id);
        self.background
            .submit_io(IoJob::ImportSequence { id, files });
        self.settle_inline();
    }

    /// Replaces the document in its tab with an empty one. The caller has made sure that loses
    /// nothing.
    pub(super) fn new_document_in_place(&mut self) {
        match self.new_blank_document() {
            Ok(document) => {
                self.discard_recovery();
                self.install_document(document, None);
            }
            Err(error) => self.report(error),
        }
    }

    /// Goes back to the saved copy of the project, giving up the changes made since.
    pub(super) fn revert(&mut self) {
        let Some(path) = self.path.clone() else {
            return;
        };
        // Giving up the changes is the point, so the dirty check does not apply to this open.
        self.revert_pending = true;
        self.start_open(&path, false);
    }

    pub(super) fn start_open(&mut self, path: &Path, recovery: bool) {
        let id = self.background.next_id();
        self.opening = Some(id);
        if std::mem::take(&mut self.revert_pending) {
            self.reverting = Some(id);
        }
        self.background.submit_io(IoJob::Open {
            id,
            path: path.to_owned(),
            recovery,
        });
        if self.background.mode() == Mode::Threads {
            self.status = Some(tr!(
                self,
                "msg-opening",
                &[("path", &path.display().to_string())]
            ));
        }
        self.settle_inline();
    }

    // ---- crash recovery --------------------------------------------------------------

    /// Turns on autosave into `dir`. Recovery files are separate from the project file.
    pub fn enable_recovery(&mut self, dir: PathBuf) {
        self.recovery.dir = Some(dir);
    }

    pub fn set_autosave_interval(&mut self, seconds: f64) {
        self.recovery.interval = seconds.max(1.0);
    }

    /// Loads a recovery file as unsaved work (it counts as dirty until saved to a project).
    pub fn recover(&mut self, path: &Path) {
        if self.is_dirty() {
            self.report(tr!(self, "msg-save-before-recover"));
            return;
        }
        self.start_open(path, true);
    }

    /// Deletes the recovery file for the current document, if there is one.
    pub fn discard_recovery(&mut self) {
        self.recovery.written = false;
        if let Some(dir) = &self.recovery.dir
            && let Err(error) = flare_storage::discard_recovery(dir, self.session.document().id())
        {
            self.status = Some(tr!(
                self,
                "msg-recovery-remove-failed",
                &[("reason", &error.to_string())],
            ));
        }
    }

    /// Writes a recovery file when there are unsaved changes and the interval has passed.
    /// Only the document itself is saved: an in-progress symbol edit is not applied yet.
    pub(super) fn autosave(&mut self, now: f64) {
        let Some(dir) = self.recovery.dir.clone() else {
            return;
        };
        if !self.session.is_dirty() {
            // Clean again (saved, or undone back to the saved state): nothing to recover.
            if self.recovery.written {
                self.discard_recovery();
            }
            self.recovery.last = Some(now);
            return;
        }
        if self
            .recovery
            .last
            .is_some_and(|last| now - last < self.recovery.interval)
        {
            return;
        }
        if self.recovery.in_flight.is_some() {
            return; // the last one is still being written
        }
        self.recovery.last = Some(now);
        let id = self.background.next_id();
        self.recovery.in_flight = Some(id);
        self.background.submit_io(IoJob::Autosave {
            id,
            dir,
            document: self.session.snapshot(),
        });
        self.settle_inline();
    }

    /// Writes the document back to where it lives, in the format of that file: a `.fla` or `.xfl`
    /// it was opened from (or last saved to) is written as an Animate document, a `.flare` as a
    /// project. A document with no file yet asks where to save.
    pub fn save(&mut self) {
        match self.path.clone() {
            Some(path) => self.submit_save(path),
            None => {
                // A close that waits for this save waits for the picker's answer too.
                self.awaiting_save_as = self.close_after_save;
                self.dialog = Some(DialogRequest::SaveAs);
            }
        }
    }

    /// The Save As picker has closed, with whatever save it led to already handed over. The
    /// shell calls this whether a place was chosen or not.
    pub fn end_save_as(&mut self) {
        self.awaiting_save_as = false;
    }

    /// Saves to `path`. Its extension decides the format (`.fla`, `.xfl` or `.flare`, in any case);
    /// a name that says none gets `.fla`, the default, as in Animate.
    pub fn save_as(&mut self, path: &Path) {
        let (path, _) = flare_runtime::resolve_save_path(path);
        self.submit_save(path);
    }

    /// The folder and the file name Save As starts from: the document's own place and name as a
    /// `.fla`, or the name of a new document in the folder last used (none, for the system to
    /// choose).
    pub fn save_as_start(&self) -> (Option<PathBuf>, String) {
        let (folder, name) = self.document_place();
        (
            folder,
            format!("{name}.{}", flare_runtime::FileFormat::DEFAULT.extension()),
        )
    }

    /// The folder and the name Publish starts from: the document's own, so `scene.fla` publishes
    /// `scene.swf`, `scene.mp4` and the rest beside it, or `Untitled` for a new document. The name
    /// has no ending, as every format ticked adds its own.
    pub fn publish_start(&self) -> (Option<PathBuf>, String) {
        self.document_place()
    }

    /// The document's folder and its name without the ending.
    fn document_place(&self) -> (Option<PathBuf>, String) {
        let name = match self.path.as_deref().and_then(Path::file_stem) {
            Some(stem) => stem.to_string_lossy().into_owned(),
            None => tr!(self, "untitled"),
        };
        let folder = self
            .path
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_owned);
        (folder, name)
    }

    fn submit_save(&mut self, path: PathBuf) {
        // Saving writes the whole document, so pending symbol edits are applied first.
        if !self.exit_all_symbols() {
            return;
        }
        // The file is written off the UI thread from a snapshot, so editing carries on while it
        // is written; whatever changes meanwhile simply stays unsaved. A failure leaves the
        // document unsaved and the old file as it was.
        self.background.submit_io(IoJob::Save {
            path,
            document: self.session.snapshot(),
        });
        self.settle_inline();
    }
}
