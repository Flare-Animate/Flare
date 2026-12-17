//! Adding a decoded audio file to an existing project, and reading a sound's waveform.

use anyhow::{Context, Result, bail};
use flare_commands::Command;
use serde_json::{Value, json};
use std::path::Path;

use super::{commit, open};

/// What `flare sound-import` is asked.
#[derive(clap::Args)]
pub struct SoundImportArgs {
    pub path: std::path::PathBuf,
    pub sound: std::path::PathBuf,
    /// Frame at which playback starts (zero based).
    #[arg(long, default_value_t = 0)]
    pub at: u32,
}

/// What `flare sound-stretch` is asked.
#[derive(clap::Args)]
pub struct SoundStretchArgs {
    pub path: std::path::PathBuf,
    /// The layer the sound is on, by ID.
    #[arg(long)]
    pub layer: uuid::Uuid,
    /// The frame the sound starts on (zero based).
    #[arg(long)]
    pub start: u32,
    /// How long it plays against how long it was recorded, 25 to 400 (100 as recorded).
    #[arg(long)]
    pub percent: u16,
}

/// Stretches the sound a layer starts at a frame, keeping its pitch, as one undo step.
pub fn sound_stretch(args: &SoundStretchArgs) -> Result<Value> {
    let stretch = flare_document::Stretch::new(args.percent).with_context(|| {
        format!(
            "--percent is {} to {}, not {}",
            flare_document::Stretch::LEAST,
            flare_document::Stretch::MOST,
            args.percent
        )
    })?;
    let mut session = open(&args.path)?;
    let (scene, layer) = super::target_layer(&session, Some(args.layer))?;
    let commands =
        flare_editor::media::stretch_cue(session.document(), scene, layer, args.start, stretch)?;
    let changed = !commands.is_empty();
    session.apply(commands)?;
    commit(&session, &args.path)?;
    Ok(
        json!({ "layer": args.layer, "start": args.start, "percent": args.percent, "changed": changed }),
    )
}

/// Adds a sound as a new layer and one cue, in one validated edit.
pub fn sound_import(path: &Path, sound_path: &Path, at: u32) -> Result<Value> {
    let metadata = std::fs::metadata(sound_path)
        .with_context(|| format!("cannot inspect {}", sound_path.display()))?;
    if !metadata.is_file() {
        bail!("sound import requires a regular file");
    }
    if metadata.len() > flare_runtime::MAX_AUDIO_INPUT_BYTES as u64 {
        bail!(
            "sound file is larger than {} bytes",
            flare_runtime::MAX_AUDIO_INPUT_BYTES
        );
    }
    let bytes = std::fs::read(sound_path)
        .with_context(|| format!("cannot read {}", sound_path.display()))?;
    let name = sound_path.file_stem().map_or_else(
        || "Sound".to_owned(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    let made = flare_runtime::sound_layer(&name, bytes, at)?;
    let mut session = open(path)?;
    let scene = session
        .document()
        .scenes()
        .first()
        .map(|scene| scene.id())
        .context("the project has no scene")?;
    let sound_id = made.sound.id();
    let layer_id = made.layer.id();
    session.apply([
        Command::AddSound(made.sound),
        Command::AddLayer {
            scene,
            layer: made.layer,
        },
    ])?;
    commit(&session, path)?;
    Ok(json!({
        "sound": sound_id.as_uuid(),
        "layer": layer_id.as_uuid(),
        "name": name,
        "start": at,
        "seconds": made.seconds,
    }))
}

/// Each sound's `[low, high]` on every frame from its cue, or only the one `sound` names.
pub fn sound_waveform(path: &Path, sound: Option<&str>) -> Result<Value> {
    let session = open(path)?;
    Ok(flare_runtime::sound_waveforms(session.document(), sound)?)
}
