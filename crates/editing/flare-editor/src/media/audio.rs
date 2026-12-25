//! Sounds in the Library: listed beside the pictures and videos, placed on the timeline as a cue
//! that starts the sound at a frame of a layer, and moved like a clip, along its row, onto
//! another layer's row or below the layers onto a new one. A video's own sound is not listed: it
//! goes where the video's clips go.

use flare_commands::Command;
use flare_core::{LayerId, SceneId, SoundId};
use flare_document::{Document, Layer, MAX_SOUNDS, MAX_TOTAL_SOUND_BYTES, Sound, SoundCue};

use super::{Asset, AssetId, MediaRefusal, Placed, Track};
use crate::timeline_view::sound_frames;

/// The sounds of the library no video owns.
pub(super) fn sound_assets(document: &Document) -> Vec<Asset> {
    let owned: Vec<SoundId> = document.video_sounds().collect();
    document
        .sounds()
        .iter()
        .filter(|s| !owned.contains(&s.id()))
        .map(|s| sound_asset(document, s))
        .collect()
}

pub(super) fn sound_asset(document: &Document, sound: &Sound) -> Asset {
    let per_second = document.frame_rate().per_second();
    Asset {
        id: AssetId::Sound(sound.id()),
        name: sound.name().to_owned(),
        size: (0, 0),
        frames: u32::try_from(sound_frames(sound.seconds(), per_second).max(1)).unwrap_or(u32::MAX),
        file: None,
        rate: None,
        bytes: sound.data().len() as u64,
        sound_seconds: Some(sound.seconds()),
    }
}

/// The commands that add `sound` to the library, and its identity; refused past the number of
/// sounds or the room for them a document has.
pub fn add_sound(
    document: &Document,
    sound: Sound,
) -> Result<(Vec<Command>, SoundId), MediaRefusal> {
    if document.sounds().len() >= MAX_SOUNDS {
        return Err(MediaRefusal::TooManySounds);
    }
    let held: usize = document.sounds().iter().map(|s| s.data().len()).sum();
    if held.saturating_add(sound.data().len()) > MAX_TOTAL_SOUND_BYTES {
        return Err(MediaRefusal::SoundTooLarge);
    }
    let id = sound.id();
    Ok((vec![Command::AddSound(sound)], id))
}

/// Whether a sound can start on `layer`: any layer that is not locked, a folder or the camera.
pub fn takes_sound(layer: &Layer) -> bool {
    sound_refusal(layer).is_ok()
}

pub(super) fn sound_refusal(layer: &Layer) -> Result<(), MediaRefusal> {
    if layer.is_locked() {
        Err(MediaRefusal::Locked)
    } else if layer.is_folder() {
        Err(MediaRefusal::WrongLayer("folder"))
    } else if layer.is_camera() {
        Err(MediaRefusal::WrongLayer("camera"))
    } else {
        Ok(())
    }
}

pub(super) fn scene_layer(
    document: &Document,
    scene: SceneId,
    layer: LayerId,
) -> Result<&Layer, MediaRefusal> {
    document
        .scenes()
        .iter()
        .find(|s| s.id() == scene)
        .ok_or(MediaRefusal::NoSuchScene)?
        .timeline()
        .layers()
        .iter()
        .find(|l| l.id() == layer)
        .ok_or(MediaRefusal::NoSuchLayer)
}

/// The commands that start `sound` at `frame` on `track`: a cue on that layer (where no other
/// sound starts on that frame), or a new layer at the bottom, named after it.
pub(super) fn place_sound(
    document: &Document,
    scene: SceneId,
    sound: SoundId,
    track: Track,
    frame: u32,
) -> Result<Placed, MediaRefusal> {
    let found = document.sound(sound).ok_or(MediaRefusal::NoSuchAsset)?;
    let frames = sound_asset(document, found).frames;
    let cue = SoundCue::new(frame, sound);
    let (commands, layer) = cue_on(document, scene, track, cue, found.name(), None)?;
    Ok(Placed {
        commands,
        layer,
        start: frame,
        frames,
    })
}

/// The commands that put `cue` on `track`, leaving out the cue of `leaving` (a layer, and the
/// frame its cue starts on) when it is the same layer.
fn cue_on(
    document: &Document,
    scene: SceneId,
    track: Track,
    cue: SoundCue,
    name: &str,
    leaving: Option<(LayerId, u32)>,
) -> Result<(Vec<Command>, LayerId), MediaRefusal> {
    match track {
        Track::NewLayer => {
            document
                .scenes()
                .iter()
                .find(|s| s.id() == scene)
                .ok_or(MediaRefusal::NoSuchScene)?;
            let id = LayerId::new();
            let layer = Layer::new(id, name, vec![])
                .map_err(|e| MediaRefusal::Build(e.to_string()))?
                .with_cues(vec![cue])
                .map_err(|e| MediaRefusal::Build(e.to_string()))?;
            Ok((vec![Command::AddLayer { scene, layer }], id))
        }
        Track::Layer(id) => {
            let layer = scene_layer(document, scene, id)?;
            sound_refusal(layer)?;
            let mut cues: Vec<SoundCue> = layer
                .cues()
                .iter()
                .filter(|c| leaving != Some((id, c.start)))
                .copied()
                .collect();
            if cues.iter().any(|c| c.start == cue.start) {
                return Err(MediaRefusal::SoundThere);
            }
            cues.push(cue);
            Ok((
                vec![Command::SetCues {
                    scene,
                    layer: id,
                    cues,
                }],
                id,
            ))
        }
    }
}

/// The commands that move the sound starting at `start` on `layer` to start at `to` on `track`
/// (the same layer, another, or a new one at the bottom), as one undo step, and the layer it is
/// then on. A sound is moved the way a clip is: by its bar, freely along and across the rows.
pub fn move_cue(
    document: &Document,
    scene: SceneId,
    layer: LayerId,
    start: u32,
    track: Track,
    to: u32,
) -> Result<(Vec<Command>, LayerId), MediaRefusal> {
    let from = scene_layer(document, scene, layer)?;
    sound_refusal(from)?;
    let cue = from
        .cues()
        .iter()
        .find(|c| c.start == start)
        .copied()
        .ok_or(MediaRefusal::NoSuchAsset)?;
    let name = document
        .sound(cue.sound)
        .map_or_else(|| from.name().to_owned(), |s| s.name().to_owned());
    let moved = SoundCue { start: to, ..cue };
    let (mut commands, onto) = cue_on(document, scene, track, moved, &name, Some((layer, start)))?;
    if onto != layer {
        let rest: Vec<SoundCue> = from
            .cues()
            .iter()
            .filter(|c| c.start != start)
            .copied()
            .collect();
        commands.insert(
            0,
            Command::SetCues {
                scene,
                layer,
                cues: rest,
            },
        );
    }
    Ok((commands, onto))
}

/// Whether any cue in the document plays `sound`.
pub(super) fn cued(document: &Document, sound: SoundId) -> bool {
    document
        .scenes()
        .iter()
        .map(flare_document::Scene::timeline)
        .chain(
            document
                .symbols()
                .iter()
                .map(flare_document::Symbol::timeline),
        )
        .any(|t| t.cues().any(|(_, c)| c.sound == sound))
}

#[cfg(test)]
#[path = "audio_tests.rs"]
mod tests;

/// The command that trims the sound `layer` starts at frame `start` to `trim` (Animate's Edit
/// Envelope: how much is cut from its beginning, how long of it is heard), as one undo step.
pub fn trim_cue(
    document: &Document,
    scene: SceneId,
    layer: LayerId,
    start: u32,
    trim: flare_document::SoundTrim,
) -> Result<Vec<Command>, MediaRefusal> {
    let on = scene_layer(document, scene, layer)?;
    sound_refusal(on)?;
    if !on.cues().iter().any(|c| c.start == start) {
        return Err(MediaRefusal::NoSuchAsset);
    }
    let cues: Vec<SoundCue> = on
        .cues()
        .iter()
        .map(|c| {
            if c.start == start {
                c.trimmed(trim)
            } else {
                *c
            }
        })
        .collect();
    Ok(vec![Command::SetCues { scene, layer, cues }])
}

/// The command that plays the sound `layer` starts at frame `start` `stretch` as long, at its
/// own pitch, as one undo step; none when it already is.
pub fn stretch_cue(
    document: &Document,
    scene: SceneId,
    layer: LayerId,
    start: u32,
    stretch: flare_document::Stretch,
) -> Result<Vec<Command>, MediaRefusal> {
    let on = scene_layer(document, scene, layer)?;
    sound_refusal(on)?;
    let Some(found) = on.cues().iter().find(|c| c.start == start) else {
        return Err(MediaRefusal::NoSuchAsset);
    };
    if found.stretch == stretch {
        return Ok(Vec::new());
    }
    let cues: Vec<SoundCue> = on
        .cues()
        .iter()
        .map(|c| {
            if c.start == start {
                c.stretched(stretch)
            } else {
                *c
            }
        })
        .collect();
    Ok(vec![Command::SetCues { scene, layer, cues }])
}
