//! Copy in one document, Paste in another: the clipboards belong to the window, not to a tab, so
//! they go along when another tab is chosen, and each remembers the document it was copied from.
//! What the copied art needs from that document's library (its symbols, pictures and sounds) is
//! brought into the one it is pasted into, in the same undo step as the paste
//! (`flare_editor::carry`).

use std::sync::Arc;

use flare_commands::Command;
use flare_document::{Document, FrameSpan};
use flare_editor::carry::{carry, rebind_content};
use flare_editor::frames::FrameClip;

use super::*;

/// What Copy Frames remembered: the frames of each layer copied, the top one first, and the
/// document they were copied from.
#[derive(Clone, Debug)]
pub(super) struct FrameClips {
    /// Each layer's name and its frames; `None` for a layer selected with nothing in the frames,
    /// so the layers under it still land on the layers they were copied from.
    pub(super) layers: Vec<(String, Option<FrameClip>)>,
    pub(super) library: Arc<Document>,
}

impl FrameClips {
    /// How many frames the copy covers: the longest of its layers.
    pub(super) fn length(&self) -> u32 {
        self.layers
            .iter()
            .filter_map(|(_, c)| c.as_ref())
            .map(FrameClip::length)
            .max()
            .unwrap_or(1)
    }
}

/// The stage's clipboard made ready for the document being edited.
pub(super) struct Pasting {
    /// What brings the art's symbols, pictures and sounds into this document, to go first.
    pub(super) carried: Vec<Command>,
    /// This document as it is once they are in, to plan the paste on; `None` when nothing had
    /// to be brought.
    pub(super) staged: Option<Document>,
    /// The items, pointed at this document's pictures.
    pub(super) items: Vec<ops::ClipItem>,
}

impl Workspace {
    /// Whether Edit > Copy, Cut or Paste can act. They act as their keys do: on the frames after
    /// a click in the timeline, else on the stage.
    pub(super) fn clip_key_enabled(&self, action: flare_menubar::MenuAction) -> bool {
        let frames = self.frame_focus.on_frames;
        match action {
            flare_menubar::MenuAction::Paste => {
                !self.clipboard.is_empty() || (frames && self.frame_clipboard.is_some())
            }
            _ => self.has_selection() || (frames && self.active_layer_id().is_some()),
        }
    }

    /// The stage's clipboard, ready to paste here: what the document it was copied from must
    /// lend this one, and the items as they are to be pasted. `Err` with the reason when what
    /// they need cannot be brought.
    pub(super) fn clipboard_here(&self) -> Result<Pasting, String> {
        let here = self.document();
        let Some(library) = &self.clip_library else {
            return Ok(Pasting {
                carried: Vec::new(),
                staged: None,
                items: self.clipboard.clone(),
            });
        };
        let carried = carry(
            here,
            library,
            self.clipboard.iter().map(ops::ClipItem::content),
            [],
        );
        let items = self
            .clipboard
            .iter()
            .map(|item| {
                let content = rebind_content(item.content(), &carried.same_picture);
                item.clone().with_content(content)
            })
            .collect();
        let staged = flare_commands::apply_all(here, carried.commands.iter().cloned())
            .map_err(|e| e.to_string())?;
        Ok(Pasting {
            carried: carried.commands,
            staged,
            items,
        })
    }

    /// Remembers the selected frames (or, with none selected, the current frame) for Paste
    /// Frames, with the sounds heard in them: of every layer a box selected, or of the active
    /// layer.
    pub fn copy_frames(&mut self) {
        match self.frames_to_copy() {
            Some(clips) => {
                self.frame_clipboard = Some(clips);
                self.frame_focus.frames_copied_last = true;
            }
            None => self.report(tr!(self, "msg-nothing-to-copy")),
        }
    }

    /// What Copy Frames takes: the frames in play of each layer selected, top first. `None`
    /// when none of them holds anything there.
    pub(super) fn frames_to_copy(&self) -> Option<FrameClips> {
        let (_, from, to) = self.frames_in_play()?;
        let layers = self.frame_layers_in_play();
        let mut clips: Vec<(String, Option<FrameClip>)> = layers
            .iter()
            .filter_map(|id| self.layer(*id))
            .map(|layer| {
                let clip =
                    flare_editor::frames::copy_frames_heard(self.document(), layer, from, to);
                (layer.name().to_owned(), clip)
            })
            .collect();
        // Layers with nothing above or below the copied ones are left out; between them they
        // keep the others in place.
        while clips.last().is_some_and(|(_, c)| c.is_none()) {
            clips.pop();
        }
        let first = clips.iter().position(|(_, c)| c.is_some())?;
        clips.drain(..first);
        Some(FrameClips {
            layers: clips,
            library: self.active().snapshot(),
        })
    }

    /// The layers the frame commands act on, in the timeline's order (top first): those a box
    /// selected, or the active one.
    pub(super) fn frame_layers_in_play(&self) -> Vec<LayerId> {
        let picked = match self.frame_range {
            Some(_) => self.selected_frame_layers(),
            None => self.active_layer_id().into_iter().collect(),
        };
        let Some(scene) = self.document().scenes().first() else {
            return picked;
        };
        scene
            .timeline()
            .layers()
            .iter()
            .map(flare_document::Layer::id)
            .filter(|id| picked.contains(id))
            .collect()
    }

    /// Pastes the remembered frames from the playhead on: the first layer copied onto the
    /// active layer, the next onto the layer under it, and so on, new layers made under the last
    /// when there are not enough. What they replace goes; symbols, pictures and sounds they need
    /// come from the document they were copied from. One undo step, and what was pasted is
    /// selected.
    pub fn paste_frames(&mut self) {
        let (Some(scene), Some(active), Some(clips)) = (
            self.scene_id(),
            self.active_layer_id(),
            self.frame_clipboard.clone(),
        ) else {
            return;
        };
        match self.frames_pasted(scene, active, &clips) {
            Ok((commands, onto)) if !onto.is_empty() => {
                self.run_batch(commands, "paste frames");
                if self.status.is_none() {
                    let last = self.frame.saturating_add(clips.length() - 1);
                    self.select_frames(onto[0], self.frame, last);
                    self.frame_range_more = onto[1..].to_vec();
                    self.set_frame(self.frame);
                    self.validate_selection();
                }
            }
            Ok(_) => {}
            Err(message) => self.report(message),
        }
    }

    /// The commands that paste `clips` at the playhead from `active` down, and the layers they
    /// land on.
    fn frames_pasted(
        &self,
        scene: SceneId,
        active: LayerId,
        clips: &FrameClips,
    ) -> Result<(Vec<Command>, Vec<LayerId>), String> {
        let here = self.document();
        let contents = clips
            .layers
            .iter()
            .filter_map(|(_, c)| c.as_ref())
            .flat_map(|c| c.spans().iter().flat_map(FrameSpan::elements));
        let cues = clips
            .layers
            .iter()
            .filter_map(|(_, c)| c.as_ref())
            .flat_map(|c| c.cues().iter());
        let carried = carry(here, &clips.library, contents, cues);
        let layers = here
            .scenes()
            .iter()
            .find(|s| s.id() == scene)
            .map(|s| s.timeline().layers())
            .unwrap_or_default();
        let Some(start) = layers.iter().position(|l| l.id() == active) else {
            return Ok((Vec::new(), Vec::new()));
        };
        // The layers frames can go on, from the active one down: not folders or the camera.
        let mut targets = layers[start..]
            .iter()
            .filter(|l| !l.is_folder() && !l.is_camera());
        let mut below = start + 1;
        let mut commands = carried.commands;
        let mut onto = Vec::new();
        for (name, clip) in &clips.layers {
            let layer = match targets.next() {
                Some(layer) => {
                    below = layers
                        .iter()
                        .position(|l| l.id() == layer.id())
                        .map_or(below, |i| i + 1);
                    layer.clone()
                }
                None => {
                    let made = flare_document::Layer::new(LayerId::new(), name, Vec::new())
                        .map_err(|e| e.to_string())?;
                    commands.push(Command::AddLayer {
                        scene,
                        layer: made.clone(),
                    });
                    commands.push(Command::MoveLayer {
                        scene,
                        layer: made.id(),
                        index: below,
                    });
                    below += 1;
                    made
                }
            };
            onto.push(layer.id());
            let Some(clip) = clip else { continue };
            let clip = if carried.same_picture.is_empty() {
                clip.clone()
            } else {
                clip.rebound(&carried.same_picture)
            };
            let pasted = flare_editor::frames::paste_frames(scene, &layer, self.frame, &clip)
                .ok_or_else(|| tr!(self, "msg-cannot-paste-past-end"))?;
            commands.extend(pasted);
        }
        Ok((commands, onto))
    }

    /// Cut Frames: remembers the frames for Paste Frames and takes them out of every layer they
    /// were copied from, so what came after moves left. One undo step.
    pub fn cut_frames(&mut self) {
        let (Some(scene), Some((_, from, to))) = (self.scene_id(), self.frames_in_play()) else {
            return;
        };
        let clips = self.frames_to_copy();
        let commands: Vec<Command> = self
            .frame_layers_in_play()
            .iter()
            .filter_map(|id| self.layer(*id))
            .filter_map(|layer| {
                // A layer that holds only a sound has no frames to take out: the sound goes.
                flare_editor::frames::remove_frames(scene, layer, from, to).or_else(|| {
                    flare_editor::frames::remove_sounds(self.document(), scene, layer, from, to)
                })
            })
            .flatten()
            .collect();
        let (Some(clips), false) = (clips, commands.is_empty()) else {
            self.report(tr!(self, "msg-nothing-to-cut"));
            return;
        };
        self.run_batch(commands, "cut frames");
        if self.status.is_none() {
            self.frame_clipboard = Some(clips);
            self.frame_focus.frames_copied_last = true;
            self.frame_range = None;
            self.frame_range_more.clear();
            self.set_frame(from);
            self.validate_selection();
        }
    }
}
