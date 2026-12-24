//! `flare media`: the pictures, videos and sounds of a project's Library, and placing them on
//! the timeline as clips and moving them there. Listing, adding, placing, trimming and removing are
//! `flare_editor::media`'s, the same the desktop app's Library uses; a video is read through
//! `flare_import` and the ffmpeg on the PATH. This reads the arguments, writes the project and
//! prints.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use clap::Subcommand;
use flare_editor::media::{self, Asset, AssetId, Track};
use flare_tools::video::{Asked, Destination, plan, plan_json};
use serde_json::{Value, json};

use crate::project;

#[derive(Subcommand)]
pub(crate) enum MediaCommand {
    /// List the pictures, videos and sounds in the Library: name, id, size and frames.
    List { path: PathBuf },
    /// Bring a picture (PNG, JPEG, GIF, BMP, TIFF, WebP and the other still formats), a video
    /// (MP4, MOV, AVI, MKV, WebM, MPEG, FLV; needs ffmpeg) or a sound (WAV, MP3, Ogg Vorbis,
    /// FLAC) into the Library. A video is read at the document's rate and at most 960 pixels a
    /// side, with its sound; `flare video-import --library` takes other choices.
    Import {
        path: PathBuf,
        file: PathBuf,
        /// The name it has in the Library; the file's by default.
        #[arg(long)]
        name: Option<String>,
        /// Also put it on the timeline from this frame, in the same step, as File > Import >
        /// Import Image does: on a new layer at the bottom of the first scene, or on --layer.
        #[arg(long)]
        frame: Option<u32>,
        /// The layer's id, with --frame; a new layer when left out.
        #[arg(long, requires = "frame")]
        layer: Option<uuid::Uuid>,
    },
    /// Put a picture, video or sound of the Library on the timeline, from --frame: on --layer
    /// (a picture or video replaces the frames it covers; a sound starts there beside them), or
    /// on a new layer at the bottom of the first scene.
    Place {
        path: PathBuf,
        /// The asset's name or id.
        asset: String,
        #[arg(long, default_value_t = 0)]
        frame: u32,
        /// The layer's id; a new layer when left out.
        #[arg(long)]
        layer: Option<uuid::Uuid>,
    },
    /// Trim a clip, as a video editor does: the keyframe at --start of --layer starts at --to
    /// instead, keeping its end (a video inside starts that much further in), and ends just
    /// before --end. Give either or both.
    Trim {
        path: PathBuf,
        #[arg(long)]
        layer: uuid::Uuid,
        #[arg(long)]
        start: u32,
        /// The frame it starts on after.
        #[arg(long)]
        to: Option<u32>,
        /// The frame after its last, after.
        #[arg(long)]
        end: Option<u32>,
    },
    /// Move what starts at --start on --layer (a keyframe, or else a sound) to start at --to:
    /// along its layer, onto --onto (a keyframe replaces the frames it lands on), or onto a new
    /// layer at the bottom with --new-layer, as dragging it on the timeline does.
    Move {
        path: PathBuf,
        #[arg(long)]
        layer: uuid::Uuid,
        #[arg(long)]
        start: u32,
        #[arg(long)]
        to: u32,
        /// The layer it goes onto; its own when left out.
        #[arg(long, conflicts_with = "new_layer")]
        onto: Option<uuid::Uuid>,
        #[arg(long)]
        new_layer: bool,
    },
    /// Update all placements of a Library image with another same-size image (names or IDs).
    ReplaceImage {
        path: PathBuf,
        asset: String,
        source: String,
    },
    /// Take a picture, video or sound out of the Library (a video with its sound, unless a sound
    /// layer plays it too); refused while the timeline shows it.
    Remove { path: PathBuf, asset: String },
}

fn asset_json(asset: &Asset) -> Value {
    json!({
        "kind": asset.id.kind_name(),
        "id": asset.id.uuid(),
        "name": asset.name,
        "width": asset.size.0,
        "height": asset.size.1,
        "frames": asset.frames,
        "file": asset.file,
        "fps": asset.rate.map(|r| r.per_second()),
        "bytes": asset.bytes,
        "sound_seconds": asset.sound_seconds,
    })
}

pub(crate) fn run(command: MediaCommand) -> Result<Value> {
    match command {
        MediaCommand::List { path } => {
            let session = project::open_session(&path)?;
            let assets = media::assets(session.document());
            Ok(json!({ "media": assets.iter().map(asset_json).collect::<Vec<_>>() }))
        }
        MediaCommand::Import {
            path,
            file,
            name,
            frame,
            layer,
        } => import(&path, &file, name, frame.map(|f| (f, layer))),
        MediaCommand::Place {
            path,
            asset,
            frame,
            layer,
        } => place(&path, &asset, frame, layer),
        MediaCommand::Trim {
            path,
            layer,
            start,
            to,
            end,
        } => {
            if to.is_none() && end.is_none() {
                bail!("say where the clip starts (--to), ends (--end), or both");
            }
            let mut session = project::open_session(&path)?;
            let (scene, layer) = project::first_scene_layer(&session, Some(layer))?;
            let commands = media::trim(session.document(), scene, layer, start, to, end)
                .with_context(|| {
                    format!(
                        "cannot trim the keyframe at {start}: there is none there, nothing changes, it would have no frames left, a keyframe is in the way, or the video has no earlier frame"
                    )
                })?;
            session.apply(commands)?;
            project::commit_session(&session, &path)?;
            let shown = session.document().scenes()[0]
                .timeline()
                .layers()
                .iter()
                .find(|l| l.id() == layer)
                .and_then(|l| l.spans().iter().find(|s| s.start() == to.unwrap_or(start)))
                .map(|s| (s.start(), s.duration().get()));
            Ok(json!({
                "layer": layer.as_uuid(),
                "start": shown.map(|s| s.0),
                "frames": shown.map(|s| s.1),
            }))
        }
        MediaCommand::Move {
            path,
            layer,
            start,
            to,
            onto,
            new_layer,
        } => {
            let mut session = project::open_session(&path)?;
            let (scene, layer) = project::first_scene_layer(&session, Some(layer))?;
            let track = match (new_layer, onto) {
                (true, _) => Track::NewLayer,
                (false, Some(id)) => {
                    Track::Layer(project::first_scene_layer(&session, Some(id))?.1)
                }
                (false, None) => Track::Layer(layer),
            };
            let (commands, onto) =
                media::move_on_timeline(session.document(), scene, layer, start, track, to)
                    .map_err(|e| anyhow!("cannot move what starts at {start}: {e}"))?;
            session.apply(commands)?;
            project::commit_session(&session, &path)?;
            Ok(json!({ "layer": onto.as_uuid(), "start": to }))
        }
        MediaCommand::ReplaceImage {
            path,
            asset,
            source,
        } => {
            let mut session = project::open_session(&path)?;
            let target = find(session.document(), &asset)?;
            let source = find(session.document(), &source)?;
            session.apply(media::replace_image(
                session.document(),
                target.id,
                source.id,
            )?)?;
            project::commit_session(&session, &path)?;
            Ok(json!({"updated":asset_json(&target)}))
        }
        MediaCommand::Remove { path, asset } => {
            let mut session = project::open_session(&path)?;
            let found = find(session.document(), &asset)?;
            let commands = media::remove(session.document(), found.id).map_err(|e| anyhow!(e))?;
            session.apply(commands)?;
            project::commit_session(&session, &path)?;
            Ok(json!({ "removed": asset_json(&found) }))
        }
    }
}

fn find(document: &flare_document::Document, name: &str) -> Result<Asset> {
    media::find(document, name)
        .with_context(|| format!("the Library has no picture, video or sound called {name:?}"))
}

fn file_name(file: &Path) -> String {
    file.file_name().map_or_else(
        || "Imported".to_owned(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// Brings `file` into the Library, and onto the timeline from a frame (on a layer, or a new one)
/// when `placing` says so, as one step.
fn import(
    path: &Path,
    file: &Path,
    name: Option<String>,
    placing: Option<(u32, Option<uuid::Uuid>)>,
) -> Result<Value> {
    let mut session = project::open_session(path)?;
    let shown = file_name(file);
    let ending = file
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let (commands, id, mut out) = if flare_import::VIDEO_EXTENSIONS.contains(&ending.as_str()) {
        let source = flare_import::probe_video(file).map_err(|e| anyhow!(e))?;
        let document = session.document();
        let settings = Asked::default()
            .settings(document, &source)
            .map_err(|e| anyhow!(e))?;
        let plan = plan(document, &source, &settings).map_err(|e| anyhow!(e))?;
        if let Some(why) = plan.too_large {
            bail!(
                "the video is too large to import: {why}; use flare video-import --library with a lower --max-minutes or --max-side"
            );
        }
        let name = name.unwrap_or_else(|| {
            file.file_stem()
                .map_or_else(|| "Video".to_owned(), |n| n.to_string_lossy().into_owned())
        });
        let placed = flare_import::import_video(document, Destination::Library, &name, file, &plan)
            .map_err(|e| anyhow!(e))?;
        let sound = flare_tools::video::sound_json(&placed.sound);
        let out = json!({ "plan": plan_json(&plan), "sound": sound });
        (placed.commands, AssetId::Video(placed.symbol), out)
    } else if flare_audio::SOUND_EXTENSIONS.contains(&ending.as_str()) {
        let size = std::fs::metadata(file)
            .with_context(|| format!("cannot read {}", file.display()))?
            .len();
        if size > flare_audio::MAX_INPUT_BYTES as u64 {
            bail!("{shown} is too large for a sound");
        }
        let bytes =
            std::fs::read(file).with_context(|| format!("cannot read {}", file.display()))?;
        let name = name.unwrap_or_else(|| {
            file.file_stem()
                .map_or_else(|| "Sound".to_owned(), |n| n.to_string_lossy().into_owned())
        });
        let sound = flare_runtime::decode_sound(&name, bytes).map_err(|e| anyhow!(e))?;
        let (commands, id) = media::add_sound(session.document(), sound).map_err(|e| anyhow!(e))?;
        (commands, AssetId::Sound(id), json!({}))
    } else if flare_import::STILL_EXTENSIONS.contains(&ending.as_str()) {
        let size = std::fs::metadata(file)
            .with_context(|| format!("cannot read {}", file.display()))?
            .len();
        if size > flare_import::MAX_STILL_BYTES as u64 {
            bail!("{shown} is too large for a picture");
        }
        let bytes =
            std::fs::read(file).with_context(|| format!("cannot read {}", file.display()))?;
        let still = flare_import::read_still(&shown, &bytes, flare_document::MAX_BITMAP_SIDE)
            .map_err(|e| anyhow!(e))?;
        let name = name.unwrap_or(shown);
        let (commands, id) = media::add_image(
            session.document(),
            &name,
            (still.kept[0], still.kept[1]),
            still.rgba,
            None,
        )
        .map_err(|e| anyhow!(e))?;
        (commands, AssetId::Image(id), json!({}))
    } else {
        bail!(
            "{shown} is not a picture, a video or a sound Flare imports; pictures end in {}, videos in {} and sounds in {}",
            flare_import::STILL_EXTENSIONS.join(", "),
            flare_import::VIDEO_EXTENSIONS.join(", "),
            flare_audio::SOUND_EXTENSIONS.join(", ")
        );
    };
    if let Some((frame, layer)) = placing {
        let (scene, track) = track_of(&session, layer)?;
        let placed = media::add_and_place(session.document(), scene, commands, id, track, frame)
            .map_err(|e| anyhow!("cannot put it on the timeline: {e}"))?;
        session.apply(placed.commands)?;
        out["layer"] = json!(placed.layer.as_uuid());
        out["start"] = json!(placed.start);
        out["frames"] = json!(placed.frames);
    } else if !commands.is_empty() {
        session.apply(commands)?;
    }
    let asset = media::asset(session.document(), id).context("imported")?;
    out["imported"] = asset_json(&asset);
    project::commit_session(&session, path)?;
    Ok(out)
}

/// The first scene, and the track a clip goes on there: `layer`, or a new layer.
fn track_of(
    session: &flare_history::EditorSession,
    layer: Option<uuid::Uuid>,
) -> Result<(flare_core::SceneId, Track)> {
    let scene = session
        .document()
        .scenes()
        .first()
        .context("the document has no scene")?
        .id();
    let track = match layer {
        Some(id) => Track::Layer(project::first_scene_layer(session, Some(id))?.1),
        None => Track::NewLayer,
    };
    Ok((scene, track))
}

fn place(path: &Path, asset: &str, frame: u32, layer: Option<uuid::Uuid>) -> Result<Value> {
    let mut session = project::open_session(path)?;
    let found = find(session.document(), asset)?;
    let (scene, track) = track_of(&session, layer)?;
    let placed =
        media::place(session.document(), scene, found.id, track, frame).map_err(|e| anyhow!(e))?;
    session.apply(placed.commands)?;
    project::commit_session(&session, path)?;
    Ok(json!({
        "asset": asset_json(&found),
        "layer": placed.layer.as_uuid(),
        "start": placed.start,
        "frames": placed.frames,
    }))
}
