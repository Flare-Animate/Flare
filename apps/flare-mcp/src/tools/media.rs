//! The pictures, videos and sounds of the Library, and placing them on the timeline as clips, as the
//! desktop app's Library does. Listing, adding, placing, trimming and removing are
//! `flare_editor::media`'s; a picture is read by `flare_import::read_still`, a video through
//! the ffmpeg on the server's PATH.

use rmcp::{handler::server::wrapper::Parameters, tool, tool_router};
use serde_json::{Value, json};

use crate::ops::{apply, first_scene, target_layer};
use crate::params_video::{ImportMedia, MoveClip, PlaceMedia, RemoveMedia, ReplaceImage, TrimClip};
use crate::server::{FlareServer, Outcome, State};
use flare_editor::media::{self, Asset, AssetId, Track};
use flare_tools::video::{Asked, Destination, plan, plan_json};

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

fn find(state: &State, name: &str) -> Result<Asset, String> {
    media::find(state.session.document(), name)
        .ok_or_else(|| format!("the Library has no picture, video or sound called {name:?}"))
}

/// What brings a file into the Library: the commands, the asset they bring, and what the reply
/// says about it besides.
type Prepared = (Vec<flare_commands::Command>, AssetId, Value);

/// Reads the video at `path` for the Library with the suggested choices.
fn import_video(state: &State, path: &std::path::Path, name: &str) -> Result<Prepared, String> {
    let source = match &state.video_tools {
        Some(tools) => flare_import::probe_video_with(tools, path),
        None => flare_import::probe_video(path),
    }
    .map_err(|e| e.to_string())?;
    let document = state.session.document();
    let settings = Asked::default()
        .settings(document, &source)
        .map_err(|e| e.to_string())?;
    let plan = plan(document, &source, &settings).map_err(|e| e.to_string())?;
    if let Some(why) = plan.too_large {
        return Err(format!(
            "the video is too large to import: {why}; use import_video with to_library and a lower max_minutes or max_side"
        ));
    }
    let placed = match &state.video_tools {
        Some(tools) => flare_import::import_video_with(
            tools,
            document,
            Destination::Library,
            name,
            path,
            &plan,
        ),
        None => flare_import::import_video(document, Destination::Library, name, path, &plan),
    }
    .map_err(|e| e.to_string())?;
    let out = json!({
        "plan": plan_json(&plan),
        "sound": flare_tools::video::sound_json(&placed.sound),
    });
    Ok((placed.commands, AssetId::Video(placed.symbol), out))
}

fn import_sound(
    state: &State,
    path: &std::path::Path,
    name: Option<String>,
) -> Result<Prepared, String> {
    let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size > flare_audio::MAX_INPUT_BYTES as u64 {
        return Err("the sound file is too large".to_owned());
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let name = name.unwrap_or_else(|| {
        path.file_stem()
            .map_or_else(|| "Sound".to_owned(), |n| n.to_string_lossy().into_owned())
    });
    let sound = flare_runtime::decode_sound(&name, bytes).map_err(|e| e.to_string())?;
    let (commands, id) =
        media::add_sound(state.session.document(), sound).map_err(|e| e.to_string())?;
    Ok((commands, AssetId::Sound(id), json!({})))
}

/// Reads the picture at `path` for the Library, called `name` or after its file.
fn import_picture(
    state: &State,
    path: &std::path::Path,
    name: Option<String>,
) -> Result<Prepared, String> {
    let file = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size > flare_import::MAX_STILL_BYTES as u64 {
        return Err(format!("{file} is too large for a picture"));
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let still = flare_import::read_still(&file, &bytes, flare_document::MAX_BITMAP_SIDE)
        .map_err(|e| e.to_string())?;
    let name = name.unwrap_or(file);
    let (commands, id) = media::add_image(
        state.session.document(),
        &name,
        (still.kept[0], still.kept[1]),
        still.rgba,
        None,
    )
    .map_err(|e| e.to_string())?;
    let out = if commands.is_empty() {
        json!({ "already_there": true })
    } else {
        json!({})
    };
    Ok((commands, AssetId::Image(id), out))
}

/// Applies what brings an asset in, and puts it on the timeline from `frame` (on `layer`, or a
/// new one) in the same undo step when a frame is given.
fn bring_in(
    state: &mut State,
    (commands, id, extra): Prepared,
    frame: Option<u32>,
    layer: Option<&str>,
) -> Result<Value, String> {
    let mut out = match frame {
        Some(frame) => {
            let scene = first_scene(state)?;
            let track = match layer {
                Some(layer) => Track::Layer(target_layer(state, Some(layer))?),
                None => Track::NewLayer,
            };
            let placed =
                media::add_and_place(state.session.document(), scene, commands, id, track, frame)
                    .map_err(|e| format!("cannot put it on the timeline: {e}"))?;
            let mut out = apply(state, placed.commands)?;
            out["layer"] = json!(placed.layer.as_uuid());
            out["start"] = json!(placed.start);
            out["frames"] = json!(placed.frames);
            out
        }
        None if layer.is_some() => return Err("give `frame` to place it on `layer`".to_owned()),
        None if commands.is_empty() => json!({ "revision": state.session.revision() }),
        None => apply(state, commands)?,
    };
    if let (Value::Object(out), Value::Object(extra)) = (&mut out, extra) {
        out.extend(extra);
    }
    let asset = media::asset(state.session.document(), id).ok_or("it was not kept")?;
    out["imported"] = asset_json(&asset);
    Ok(out)
}

#[tool_router(router = media_tools, vis = "pub(super)")]
impl FlareServer {
    #[tool(
        description = "List the pictures, videos and sounds in the Library, as its Media section does: for each its kind (image, video or audio), id, name, size in pixels, the frames it takes on the timeline, the file a video came from and its pictures a second, the bytes it takes, and how long a video's sound runs (null without one). A video's own pictures are not listed one by one."
    )]
    fn list_media(&self) -> Outcome {
        self.read(|state| {
            let assets = media::assets(state.session.document());
            Ok(json!({ "media": assets.iter().map(asset_json).collect::<Vec<_>>() }))
        })
    }

    #[tool(
        description = "Bring a picture, a video or a sound from the export directory into the Library, to place on the timeline with place_media, or straight onto it from `frame` (on `layer`, or a new layer at the bottom of the first scene) in the same step, as File > Import > Import Image does. A sound (WAV, MP3, Ogg Vorbis, FLAC) is kept as its file. A picture (PNG, JPEG, GIF, BMP, TIFF, WebP and the other still formats) is kept exactly; one the Library already has is not added twice. A video (MP4, MOV, AVI, MKV, WebM, MPEG, FLV; needs ffmpeg on the server's PATH) is read at the document's rate and at most 960 pixels a side, with its sound (`sound` in the reply says whether it was kept); import_video with to_library takes other choices. One undo step (needs write access)."
    )]
    fn import_media(&self, Parameters(args): Parameters<ImportMedia>) -> Outcome {
        self.write(args.expected_revision, |state| {
            let path = super::export::export_file(state, &args.source, "the file")?;
            let file = path
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
            let ending = path
                .extension()
                .and_then(|e| e.to_str())
                .map(str::to_ascii_lowercase)
                .unwrap_or_default();
            let prepared = if flare_import::VIDEO_EXTENSIONS.contains(&ending.as_str()) {
                let name = args.name.unwrap_or_else(|| {
                    path.file_stem()
                        .map_or_else(|| "Video".to_owned(), |n| n.to_string_lossy().into_owned())
                });
                import_video(state, &path, &name)?
            } else if flare_audio::SOUND_EXTENSIONS.contains(&ending.as_str()) {
                import_sound(state, &path, args.name)?
            } else if flare_import::STILL_EXTENSIONS.contains(&ending.as_str()) {
                import_picture(state, &path, args.name)?
            } else {
                return Err(format!(
                    "{file} is not a picture, a video or a sound Flare imports; pictures end in {}, videos in {} and sounds in {}",
                    flare_import::STILL_EXTENSIONS.join(", "),
                    flare_import::VIDEO_EXTENSIONS.join(", "),
                    flare_audio::SOUND_EXTENSIONS.join(", ")
                ));
            };
            bring_in(state, prepared, args.frame, args.layer.as_deref())
        })
    }

    #[tool(
        description = "Put a picture, video or sound of the Library (by name or id, from list_media) on the timeline from `frame`, as a video editor places a clip: on `layer` (a picture or video, fitted to the stage and centred, replaces the frames it covers; a sound starts there beside them), or on a new layer at the bottom of the first scene. A video lasts one frame per picture, plays once and is shown whole; a picture lasts to the end of the scene, at least a second. A locked layer, a folder or the camera is refused, and a reference or raster layer for a picture or video. One undo step (needs write access)."
    )]
    fn place_media(&self, Parameters(args): Parameters<PlaceMedia>) -> Outcome {
        self.write(args.expected_revision, |state| {
            let found = find(state, &args.asset)?;
            let scene = first_scene(state)?;
            let track = match args.layer.as_deref() {
                Some(layer) => Track::Layer(target_layer(state, Some(layer))?),
                None => Track::NewLayer,
            };
            let frame = args.frame.unwrap_or(0);
            let placed = media::place(state.session.document(), scene, found.id, track, frame)
                .map_err(|e| e.to_string())?;
            let mut out = apply(state, placed.commands)?;
            out["asset"] = asset_json(&found);
            out["layer"] = json!(placed.layer.as_uuid());
            out["start"] = json!(placed.start);
            out["frames"] = json!(placed.frames);
            Ok(out)
        })
    }

    #[tool(
        description = "Trim a clip on the timeline as a video editor does: the keyframe of `layer` starting at `start` starts at `to` instead, keeping its end (a video inside starts that many frames further in, so each picture stays on its frame; earlier shows earlier pictures again, down to the first), and ends just before `end`. Give either or both. Refused onto another keyframe, with no frames left, or before a video's first picture. One undo step (needs write access)."
    )]
    fn trim_clip(&self, Parameters(args): Parameters<TrimClip>) -> Outcome {
        self.write(args.expected_revision, |state| {
            if args.to.is_none() && args.end.is_none() {
                return Err("say where the clip starts (to), ends (end), or both".to_owned());
            }
            let scene = first_scene(state)?;
            let layer = target_layer(state, Some(&args.layer))?;
            let commands = media::trim(
                state.session.document(),
                scene,
                layer,
                args.start,
                args.to,
                args.end,
            )
            .ok_or_else(|| {
                format!(
                    "cannot trim the keyframe at {}: there is none there, nothing changes, it would have no frames left, a keyframe is in the way, or the video has no earlier frame",
                    args.start
                )
            })?;
            let mut out = apply(state, commands)?;
            out["start"] = json!(args.to.unwrap_or(args.start));
            Ok(out)
        })
    }

    #[tool(
        description = "Move what starts at `start` on `layer` (a keyframe, such as a clip or a drawing, or else a sound) to start at `to`: along its layer, onto `onto` (a keyframe replaces the frames it lands on there), or onto a new layer at the bottom of the first scene with `new_layer`, as dragging it on the timeline does. A video's sound moves with its clip. One undo step (needs write access)."
    )]
    fn move_clip(&self, Parameters(args): Parameters<MoveClip>) -> Outcome {
        self.write(args.expected_revision, |state| {
            let scene = first_scene(state)?;
            let layer = target_layer(state, Some(&args.layer))?;
            let track = if args.new_layer.unwrap_or(false) {
                Track::NewLayer
            } else {
                match args.onto.as_deref() {
                    Some(onto) => Track::Layer(target_layer(state, Some(onto))?),
                    None => Track::Layer(layer),
                }
            };
            let (commands, onto) = media::move_on_timeline(
                state.session.document(),
                scene,
                layer,
                args.start,
                track,
                args.to,
            )
            .map_err(|e| format!("cannot move what starts at {}: {e}", args.start))?;
            let mut out = apply(state, commands)?;
            out["layer"] = json!(onto.as_uuid());
            out["start"] = json!(args.to);
            Ok(out)
        })
    }

    #[tool(
        description = "Update all placements of a still image from another Library image of the same pixel size. Use import_media to bring in the new version first. One undo step (needs write access)."
    )]
    fn replace_image(&self, Parameters(args): Parameters<ReplaceImage>) -> Outcome {
        self.write(args.expected_revision, |state| {
            let target = find(state, &args.asset)?;
            let source = find(state, &args.source)?;
            let commands = media::replace_image(state.session.document(), target.id, source.id)
                .map_err(|e| e.to_string())?;
            let mut out = apply(state, commands)?;
            out["updated"] = asset_json(&target);
            Ok(out)
        })
    }

    #[tool(
        description = "Take a picture, video or sound out of the Library (a video with its pictures, and its sound unless a sound layer plays it too), by name or id. Refused while anything on a timeline shows it. One undo step (needs write access)."
    )]
    fn remove_media(&self, Parameters(args): Parameters<RemoveMedia>) -> Outcome {
        self.write(args.expected_revision, |state| {
            let found = find(state, &args.asset)?;
            let commands =
                media::remove(state.session.document(), found.id).map_err(|e| e.to_string())?;
            let mut out = apply(state, commands)?;
            out["removed"] = asset_json(&found);
            Ok(out)
        })
    }
}
