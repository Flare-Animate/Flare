//! Pictures and videos brought into the Library, and placed on the timeline from it. A picture
//! is read off the UI thread (`flare_import::read_still`) and added as a bitmap; a video goes
//! through the Import Video dialog, into the Library only. What an asset is and where a clip
//! goes are `flare_editor::media`'s, the same the browser, the command line and the MCP server
//! use.

use std::path::Path;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use flare_editor::media::{self, AssetId, Track};

use super::*;

/// What kind of media a file is, told by its ending.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKind {
    Image,
    Video,
    Audio,
}

/// The endings of the pictures and videos the Library imports.
pub fn media_kind(name: &str) -> Option<MediaKind> {
    let ending = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())?
        .to_ascii_lowercase();
    if flare_import::STILL_EXTENSIONS.contains(&ending.as_str()) {
        Some(MediaKind::Image)
    } else if flare_import::VIDEO_EXTENSIONS.contains(&ending.as_str()) {
        Some(MediaKind::Video)
    } else if flare_audio::SOUND_EXTENSIONS.contains(&ending.as_str()) {
        Some(MediaKind::Audio)
    } else {
        None
    }
}

/// A picture being read on another thread, and whether it goes on the stage once read.
pub(crate) struct PendingImage {
    name: String,
    to_stage: bool,
    answer: Receiver<Result<flare_import::Still, String>>,
}

fn read_image(name: &str, bytes: &[u8]) -> Result<flare_import::Still, String> {
    flare_import::read_still(name, bytes, flare_document::MAX_BITMAP_SIDE)
        .map_err(|e| e.to_string())
}

impl Workspace {
    /// Brings the picture, video or sound at `path` into the Library, and onto a new layer at the
    /// playhead when `to_stage`. False when it is none, so the caller can try another import.
    pub fn import_media(&mut self, path: &Path, to_stage: bool) -> bool {
        let name = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        match media_kind(&name) {
            Some(MediaKind::Video) => {
                self.import_video_to(path, !to_stage);
                true
            }
            Some(MediaKind::Audio) => {
                // Onto the stage it starts at the playhead on a new layer, as Import Sound does.
                self.audio.to_library = !to_stage;
                self.import_sound(path);
                true
            }
            Some(MediaKind::Image) => {
                let too_large = std::fs::metadata(path)
                    .is_ok_and(|m| m.len() > flare_import::MAX_STILL_BYTES as u64);
                if too_large {
                    let reason = tr!(self, "media-too-large");
                    self.media_failed(&name, &reason);
                } else {
                    match std::fs::read(path) {
                        Ok(bytes) => self.import_image_bytes(&name, bytes, to_stage),
                        Err(error) => self.media_failed(&name, &error.to_string()),
                    }
                }
                true
            }
            None => false,
        }
    }

    /// Brings a picture already in memory, called `name`, into the Library (and onto the stage
    /// when `to_stage`), as a browser's file picker gives it.
    pub fn import_image_bytes(&mut self, name: &str, bytes: Vec<u8>, to_stage: bool) {
        if self.in_symbol() {
            self.report(tr!(self, "media-leave-symbol"));
            return;
        }
        let threads =
            !cfg!(target_arch = "wasm32") && self.background.mode() == flare_runtime::Mode::Threads;
        if !threads {
            let result = read_image(name, &bytes);
            return self.take_image(name, to_stage, result);
        }
        let (send, answer) = channel();
        let file = name.to_owned();
        let started = std::thread::Builder::new()
            .name("media-import".into())
            .spawn(move || {
                // Nobody waiting means the document closed; nothing is lost.
                let _ = send.send(read_image(&file, &bytes));
            });
        match started {
            Ok(_) => {
                self.media_pending.push(PendingImage {
                    name: name.to_owned(),
                    to_stage,
                    answer,
                });
                self.status = Some(tr!(self, "media-reading", &[("name", name)]));
            }
            Err(error) => self.media_failed(name, &error.to_string()),
        }
    }

    /// Takes the pictures read since the last frame; true while any is still being read.
    pub(crate) fn poll_media_import(&mut self) -> bool {
        let mut done = Vec::new();
        self.media_pending
            .retain(|pending| match pending.answer.try_recv() {
                Ok(result) => {
                    done.push((pending.name.clone(), pending.to_stage, result));
                    false
                }
                Err(TryRecvError::Empty) => true,
                Err(TryRecvError::Disconnected) => {
                    done.push((
                        pending.name.clone(),
                        pending.to_stage,
                        Err("the reading stopped".to_owned()),
                    ));
                    false
                }
            });
        for (name, to_stage, result) in done {
            self.take_image(&name, to_stage, result);
        }
        !self.media_pending.is_empty()
    }

    fn take_image(
        &mut self,
        name: &str,
        to_stage: bool,
        result: Result<flare_import::Still, String>,
    ) {
        if self.status.is_some() {
            self.status = None;
        }
        let still = match result {
            Ok(still) => still,
            Err(error) => return self.media_failed(name, &error),
        };
        let added = media::add_image(
            self.session.document(),
            name,
            (still.kept[0], still.kept[1]),
            still.rgba,
            None,
        );
        let (commands, id) = match added {
            Ok(added) => added,
            Err(error) => return self.media_failed(name, &error.to_string()),
        };
        let asset = AssetId::Image(id);
        if to_stage {
            // Into the Library and onto the timeline together, so one undo takes both back.
            self.library.selected_media = Some(asset);
            return self.place_added(commands, asset, Track::NewLayer, self.frame);
        }
        let label = tr!(self, "media-import-step");
        if !commands.is_empty()
            && let Err(error) = self.session.apply_labeled(commands, &label)
        {
            return self.media_failed(name, &error.to_string());
        }
        self.library.selected_media = Some(asset);
        self.show_pane(Pane::Library);
        self.report(tr!(self, "media-in-library", &[("name", name)]));
    }

    fn media_failed(&mut self, name: &str, error: &str) {
        let message = tr!(self, "media-error", &[("name", name), ("error", error)]);
        self.report(message);
    }

    /// Puts `asset` on `track` from `frame` as one undo step, and makes its layer the active one.
    pub fn place_media(&mut self, asset: AssetId, track: Track, frame: u32) {
        self.place_added(Vec::new(), asset, track, frame);
    }

    /// Runs `added`, which brings `asset` into the Library, and puts it on `track` from `frame`,
    /// as one undo step; with nothing added, [`Self::place_media`].
    fn place_added(
        &mut self,
        added: Vec<flare_commands::Command>,
        asset: AssetId,
        track: Track,
        frame: u32,
    ) {
        // A sound from the Library can go inside a symbol: the symbol being edited knows the
        // project's sounds. Pictures and videos are placed on the scene.
        let sound = added.is_empty() && matches!(asset, AssetId::Sound(_));
        if self.in_symbol() && !sound {
            self.report(tr!(self, "media-leave-symbol"));
            return;
        }
        let Some(scene) = self.scene_id() else {
            return;
        };
        match media::add_and_place(self.document(), scene, added, asset, track, frame) {
            Ok(placed) => {
                let label = tr!(self, "media-place-step");
                if let Err(error) = self.active_mut().apply_labeled(placed.commands, &label) {
                    let message = tr!(self, "media-cannot-place", &[("error", &error.to_string())]);
                    self.report(message);
                    return;
                }
                self.select_layer(placed.layer);
                self.frame_range = None;
                self.set_frame(placed.start);
                self.validate_selection();
                self.status = None;
            }
            Err(error) => {
                let message = tr!(self, "media-cannot-place", &[("error", &error.to_string())]);
                self.report(message);
            }
        }
    }

    /// The layer a clip placed at the playhead goes on: the active one when it takes pictures,
    /// else a new layer.
    pub(super) fn media_track(&self) -> Track {
        match self.active_layer_id().and_then(|id| self.layer(id)) {
            Some(layer) if media::takes_clips(layer) => Track::Layer(layer.id()),
            _ => Track::NewLayer,
        }
    }
}
