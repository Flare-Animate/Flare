//! Importing sounds and keeping the sound card in step.

use flare_commands::Command;
use flare_core::LayerId;
use flare_document::Layer;
use flare_runtime::{AudioJob, Mode};
use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;

use flare_audio::Excerpt;

use super::*;

impl Workspace {
    // ---- sound ------------------------------------------------------------------------

    /// Imports a sound file: it is read and decoded on a worker, then added to the project with
    /// a cue at the current frame on a new layer, as one undo step.
    /// Inside a symbol the sound goes on a new layer of the symbol, never to the Library only:
    /// it joins the project's library when the symbol is left.
    pub fn import_sound(&mut self, path: &Path) {
        if self.in_symbol() {
            self.audio.to_library = false;
        }
        let id = self.background.next_id();
        self.audio.importing = Some(id);
        self.background.submit_audio(AudioJob::Import {
            id,
            path: path.to_owned(),
        });
        if self.background.mode() == Mode::Threads {
            self.status = Some(format!("Importing {}...", path.display()));
        }
        self.settle_inline();
    }

    /// Imports an audio file already held in memory, as by a browser file picker.
    pub fn import_sound_bytes(&mut self, name: &str, bytes: Vec<u8>) {
        if self.in_symbol() {
            self.audio.to_library = false;
        }
        let id = self.background.next_id();
        self.audio.importing = Some(id);
        self.background.submit_audio(AudioJob::ImportBytes {
            id,
            name: name.to_owned(),
            bytes,
        });
        if self.background.mode() == Mode::Threads {
            self.status = Some(format!("Importing {name}..."));
        }
        self.settle_inline();
    }

    pub(super) fn add_sound(&mut self, path: &Path, bytes: Vec<u8>, audio: flare_audio::Decoded) {
        let Some(scene) = self.scene_id() else {
            return;
        };
        let name = path
            .file_stem()
            .map_or_else(|| "Sound".to_owned(), |n| n.to_string_lossy().into_owned());
        let id = flare_core::SoundId::new();
        let sound = match flare_document::Sound::new(
            id,
            name.clone(),
            bytes,
            audio.audio.sample_rate(),
            audio.audio.channels(),
            audio.audio.frames() as u64,
        ) {
            Ok(sound) => sound,
            Err(error) => return self.report(format!("Cannot import {name}: {error}")),
        };
        if std::mem::take(&mut self.audio.to_library) {
            return self.keep_sound_in_library(sound, audio);
        }
        let layer_id = LayerId::new();
        let cue = flare_document::SoundCue::new(self.frame, id);
        let layer = match Layer::new(layer_id, format!("Sound: {name}"), vec![])
            .map_err(|e| e.to_string())
            .and_then(|l| l.with_cues(vec![cue]).map_err(|e| e.to_string()))
        {
            Ok(layer) => layer,
            Err(message) => return self.report(format!("Cannot import {name}: {message}")),
        };
        self.run_batch(
            vec![Command::AddSound(sound), Command::AddLayer { scene, layer }],
            "import the sound",
        );
        if self.status.is_none() {
            // The layer being drawn on stays the active one, so frames added after the import
            // (F5 at a frame ahead) lengthen the drawing, not the sound's own layer.
            self.audio.decoded.insert(id, audio);
        }
    }

    /// Adds an imported sound to the Library only, chosen there to be dragged onto the timeline.
    fn keep_sound_in_library(&mut self, sound: flare_document::Sound, audio: flare_audio::Decoded) {
        let (id, name) = (sound.id(), sound.name().to_owned());
        let commands = match flare_editor::media::add_sound(self.document(), sound) {
            Ok((commands, _)) => commands,
            Err(error) => return self.report(format!("Cannot import {name}: {error}")),
        };
        let label = tr!(self, "media-import-step");
        if let Err(error) = self.session.apply_labeled(commands, &label) {
            return self.report(format!("Cannot import {name}: {error}"));
        }
        self.audio.decoded.insert(id, audio);
        self.library.selected_media = Some(flare_editor::media::AssetId::Sound(id));
        if self.library.section == super::symbols::LibrarySection::Symbols {
            self.library.section = super::symbols::LibrarySection::All;
        }
        self.show_pane(Pane::Library);
        self.report(tr!(self, "media-in-library", &[("name", &name)]));
    }

    /// Asks for every sound in the project to be decoded (once), and forgets decodings of
    /// sounds that are gone.
    pub(super) fn ensure_sounds_decoded(&mut self) {
        let present: HashSet<flare_core::SoundId> = self
            .document()
            .sounds()
            .iter()
            .map(flare_document::Sound::id)
            .collect();
        self.audio.decoded.retain(|id, _| present.contains(id));
        self.audio.decode_failed.retain(|id| present.contains(id));
        let wanted: Vec<(flare_core::SoundId, Arc<[u8]>)> = self
            .document()
            .sounds()
            .iter()
            .filter(|s| {
                !self.audio.decoded.contains_key(&s.id())
                    && !self.audio.decoding.contains(&s.id())
                    && !self.audio.decode_failed.contains(&s.id())
            })
            .map(|s| (s.id(), s.shared_data()))
            .collect();
        for (sound, data) in wanted {
            self.audio.decoding.insert(sound);
            self.background
                .submit_audio(AudioJob::Decode { sound, data });
        }
        self.settle_inline();
    }

    /// Keeps the sound card in step with the timeline: sounds start when playing starts, again
    /// when the timeline wraps or jumps back, and stop when it pauses. Moving the paused
    /// playhead is silent. Playing from inside a sound plays the rest of it, and the sounds of
    /// the symbols on the stage, nested or not, play with them unless their instance is silent.
    pub(super) fn sync_audio(&mut self) {
        let now = (self.playing, self.frame);
        let before = self.audio.synced.replace(now);
        let rate = self.document().frame_rate();
        let fps = rate.per_second();
        let (was_playing, was_frame) = before.unwrap_or((false, 0));
        if !self.playing {
            if was_playing {
                self.audio.events.push(AudioEvent::Stop);
            }
            return;
        }
        // A jump back (the loop wrapping, or the playhead moved) or a jump of over a second
        // forward starts the sounds over from where the playhead is; ordinary playback does not.
        let jumped = self.frame < was_frame || f64::from(self.frame - was_frame) > fps;
        if was_playing && !jumped {
            return;
        }
        self.audio.events.push(AudioEvent::Stop);
        if self.muted {
            return;
        }
        let events = self.starts_from_playhead(fps);
        self.audio.events.extend(events);
    }

    /// What playing from the playhead starts: every sound of the timeline being edited, those
    /// inside its symbols too, whole when it starts ahead and the rest of it when it began
    /// before; and each video clip's sound in step with its pictures.
    fn starts_from_playhead(&self, fps: f64) -> Vec<AudioEvent> {
        let mut events = Vec::new();
        let document = self.document();
        let Some(scene) = document.scenes().first() else {
            return events;
        };
        for start in flare_eval::sound_starts(document, scene.id()) {
            let Some(decoded) = self.audio.decoded.get(&start.sound) else {
                continue;
            };
            if !start.stretch.is_none() {
                events.extend(self.stretched_start(&start, fps));
                continue;
            }
            // Begun before the playhead: what is left of its trimmed part, if it still sounds.
            let (delay_seconds, elapsed) = if start.frame >= self.frame {
                (f64::from(start.frame - self.frame) / fps, 0.0)
            } else {
                (0.0, f64::from(self.frame - start.frame) / fps)
            };
            let Some((offset, length)) = start.heard_after(elapsed, decoded.audio.seconds()) else {
                continue;
            };
            let excerpt = match length {
                Some(length) => Excerpt::slice(offset, length),
                None => Excerpt::from(offset),
            };
            events.push(AudioEvent::Play {
                audio: Arc::clone(&decoded.audio),
                delay_seconds,
                excerpt,
            });
        }
        for (layer, clip) in document.clip_sounds(scene.timeline()) {
            let Some(decoded) = self.audio.decoded.get(&clip.sound) else {
                continue;
            };
            if let (true, Some((offset, length))) =
                (layer.is_visible(), clip.heard_from(self.frame, fps))
            {
                events.push(AudioEvent::Play {
                    audio: Arc::clone(&decoded.audio),
                    delay_seconds: f64::from(clip.start.saturating_sub(self.frame)) / fps,
                    excerpt: Excerpt::slice(offset, length),
                });
            }
        }
        events
    }

    /// What playing from the playhead starts of a stretched cue: the rest of its stretched part,
    /// made ahead on the sound worker (nothing until it is ready).
    fn stretched_start(&self, start: &flare_eval::SoundStart, fps: f64) -> Option<AudioEvent> {
        let key = flare_runtime::StretchKey {
            sound: start.sound,
            trim: start.trim,
            stretch: start.stretch,
        };
        let audio = self.audio.stretched.get(&key)?;
        let (delay_seconds, elapsed) = if start.frame >= self.frame {
            (f64::from(start.frame - self.frame) / fps, 0.0)
        } else {
            (0.0, f64::from(self.frame - start.frame) / fps)
        };
        (elapsed < audio.seconds()).then(|| AudioEvent::Play {
            audio: Arc::clone(audio),
            delay_seconds,
            excerpt: Excerpt::from(elapsed),
        })
    }

    /// Makes ahead, on the sound worker, the part of each decoded sound that a stretched cue
    /// plays, so playing has it at once. Looked for again only when the document changes.
    pub(super) fn ensure_sounds_stretched(&mut self) {
        let revision = self.active().revision();
        if self.audio.stretch_revision == Some(revision) {
            return;
        }
        let document = self.document();
        let timelines = document
            .scenes()
            .iter()
            .map(flare_document::Scene::timeline)
            .chain(
                document
                    .symbols()
                    .iter()
                    .map(flare_document::Symbol::timeline),
            );
        let wanted: HashSet<flare_runtime::StretchKey> = timelines
            .flat_map(|t| t.cues().map(|(_, cue)| *cue))
            .filter(|cue| !cue.stretch.is_none())
            .map(|cue| flare_runtime::StretchKey {
                sound: cue.sound,
                trim: cue.trim,
                stretch: cue.stretch,
            })
            .collect();
        // A sound not decoded yet is looked for again next time.
        let ready = wanted
            .iter()
            .all(|k| self.audio.decoded.contains_key(&k.sound));
        self.audio.stretched.retain(|key, _| wanted.contains(key));
        for key in wanted {
            if self.audio.stretched.contains_key(&key) || self.audio.stretching.contains(&key) {
                continue;
            }
            let Some(decoded) = self.audio.decoded.get(&key.sound) else {
                continue;
            };
            let audio = Arc::clone(&decoded.audio);
            self.audio.stretching.insert(key);
            self.background
                .submit_audio(AudioJob::Stretch { key, audio });
        }
        if ready {
            self.audio.stretch_revision = Some(revision);
        }
        self.settle_inline();
    }

    /// The waveform of a sound in the project, once it has been decoded.
    pub(super) fn sound_peaks(&self, sound: flare_core::SoundId) -> Option<&flare_audio::Peaks> {
        self.audio.decoded.get(&sound).map(|d| d.peaks.as_ref())
    }

    /// What to do with the sound card since the last call.
    pub fn take_audio_events(&mut self) -> Vec<AudioEvent> {
        std::mem::take(&mut self.audio.events)
    }
}
