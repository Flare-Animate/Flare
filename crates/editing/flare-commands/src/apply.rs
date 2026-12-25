//! Applying a batch of commands to a document.

use flare_core::{FrameRate, LayerId, SceneId};
use flare_document::{
    Bitmap, Content, Document, FrameSpan, Layer, Scene, ShaderAsset, Sound, Stage, Symbol,
};
use flare_game::GameSpec;

use crate::{Command, EditError, LayerChange, MAX_SCENE_NAME_CHARS};

/// Applies a batch of commands to a copy of `document` and validates the result once.
///
/// Intermediate states are not validated: only the document the batch produces has to be
/// valid, which is the same guarantee callers had, at a fraction of the cost (validation
/// walks the whole document, so checking after every command made an edit of `n` commands
/// cost `n` document walks). `None` means the batch was empty. The input is untouched.
pub fn apply_all(
    document: &Document,
    commands: impl IntoIterator<Item = Command>,
) -> Result<Option<Document>, EditError> {
    let mut commands = commands.into_iter().peekable();
    if commands.peek().is_none() {
        return Ok(None);
    }
    let mut scenes = document.scenes().to_vec();
    let mut symbols = document.symbols().to_vec();
    let mut sounds = document.sounds().to_vec();
    let mut bitmaps = document.bitmaps().to_vec();
    let mut stage = document.stage();
    let mut rate = document.frame_rate();
    let mut game = document.game().cloned();
    let mut shader_assets = document.shader_assets().to_vec();
    let mut rig_assets = document.rig_assets().to_vec();
    let mut model_assets = document.model_assets().to_vec();
    let mut stop_motion = document.stop_motion().cloned();
    for command in commands {
        if let Command::SetStopMotion(session) = command {
            stop_motion = session;
            continue;
        }
        if let Command::SetModelAssets(models) = command {
            model_assets = models;
            continue;
        }
        if let Command::SetRigAssets(rigs) = command {
            if let Some(rig) = rigs
                .iter()
                .find(|r| !symbols.iter().any(|s| s.id() == r.symbol()))
            {
                return Err(EditError::NoSuchSymbol(rig.symbol()));
            }
            rig_assets = rigs;
            continue;
        }
        step(
            &mut scenes,
            &mut symbols,
            &mut sounds,
            &mut bitmaps,
            &mut stage,
            &mut rate,
            &mut game,
            &mut shader_assets,
            command,
        )?;
    }
    // A rig goes with its symbol: one whose symbol an edit removed is dropped, as an anchored
    // attachment is.
    rig_assets.retain(|rig| symbols.iter().any(|s| s.id() == rig.symbol()));
    // The stage, the file the document came from and source attachments are carried through every edit; attachments whose
    // anchor the edit removed (a deleted layer) are dropped with it.
    Ok(Some(
        Document::new(document.id(), rate, scenes, symbols)?
            .with_sounds(sounds)?
            .with_bitmaps(bitmaps)?
            .with_stage(stage)
            .with_game(game)?
            .with_shader_assets(shader_assets)?
            .with_rig_assets(rig_assets)?
            .with_model_assets(model_assets)?
            .with_stop_motion(stop_motion)?
            .with_attachments_retained(document.attachments())
            .with_origin(document.origin().cloned()),
    ))
}

/// One command's effect on the working copy. Does not validate the whole document.
#[allow(clippy::too_many_arguments)]
fn step(
    scenes: &mut Vec<Scene>,
    symbols: &mut Vec<Symbol>,
    sounds: &mut Vec<Sound>,
    bitmaps: &mut Vec<Bitmap>,
    stage: &mut Stage,
    rate: &mut FrameRate,
    game: &mut Option<GameSpec>,
    shader_assets: &mut Vec<ShaderAsset>,
    command: Command,
) -> Result<(), EditError> {
    match command {
        Command::AddGameEntity(_)
        | Command::RemoveGameEntity(_)
        | Command::SetGameComponent { .. }
        | Command::RemoveGameComponent { .. }
        | Command::SetGameEntitySymbol { .. }
        | Command::SetGameGravity { .. } => crate::game::step(game, command)?,
        Command::AddSymbol(symbol) => symbols.push(symbol),
        Command::AddScene(scene) => scenes.push(scene),
        Command::RenameScene { scene, name } => {
            let name = name.trim();
            if name.is_empty() || name.chars().count() > MAX_SCENE_NAME_CHARS {
                return Err(EditError::SceneName);
            }
            let slot = scenes
                .iter_mut()
                .find(|s| s.id() == scene)
                .ok_or(EditError::NoSuchScene(scene))?;
            *slot = slot.clone().with_name(name);
        }
        Command::RenameSymbol { symbol, name } => {
            let slot = symbols
                .iter_mut()
                .find(|s| s.id() == symbol)
                .ok_or(EditError::NoSuchSymbol(symbol))?;
            *slot = slot.clone().with_name(name);
        }
        Command::SetSymbolKind { symbol, kind } => {
            let slot = symbols
                .iter_mut()
                .find(|s| s.id() == symbol)
                .ok_or(EditError::NoSuchSymbol(symbol))?;
            *slot = slot.clone().with_kind(kind);
        }
        Command::RemoveSymbol(id) => {
            let before = symbols.len();
            symbols.retain(|s| s.id() != id);
            if symbols.len() == before {
                return Err(EditError::NoSuchSymbol(id));
            }
        }
        Command::MergeSymbolEdit {
            symbol,
            timeline,
            new_symbols,
        } => {
            symbols.extend(new_symbols);
            let slot = symbols
                .iter_mut()
                .find(|s| s.id() == symbol)
                .ok_or(EditError::NoSuchSymbol(symbol))?;
            *slot = slot.clone().with_timeline(timeline);
        }
        Command::ReplaceSymbolTimeline { symbol, timeline } => {
            let slot = symbols
                .iter_mut()
                .find(|s| s.id() == symbol)
                .ok_or(EditError::NoSuchSymbol(symbol))?;
            *slot = slot.clone().with_timeline(timeline);
        }
        Command::SetStage(new_stage) => *stage = new_stage,
        Command::SetFrameRate(new_rate) => *rate = new_rate,
        Command::SetShaderAssets(assets) => *shader_assets = assets,
        // Handled by the caller, which holds the rigs.
        Command::SetRigAssets(_) | Command::SetModelAssets(_) | Command::SetStopMotion(_) => {}
        Command::AddBitmap(bitmap) => {
            if let Some(same) = bitmaps
                .iter()
                .find(|b| b.content_hash() == bitmap.content_hash())
            {
                return Err(EditError::DuplicateBitmap(same.id()));
            }
            bitmaps.push(bitmap);
        }
        Command::RemoveBitmap(id) => {
            let before = bitmaps.len();
            bitmaps.retain(|b| b.id() != id);
            if bitmaps.len() == before {
                return Err(EditError::NoSuchBitmap(id));
            }
        }
        Command::ReplaceBitmap(bitmap) => {
            let slot = bitmaps
                .iter_mut()
                .find(|b| b.id() == bitmap.id())
                .ok_or(EditError::NoSuchBitmap(bitmap.id()))?;
            if (slot.width(), slot.height()) != (bitmap.width(), bitmap.height()) {
                return Err(EditError::BitmapSize(bitmap.id()));
            }
            *slot = bitmap;
        }
        Command::AddSound(sound) => sounds.push(sound),
        Command::RemoveSound(id) => {
            let before = sounds.len();
            sounds.retain(|s| s.id() != id);
            if sounds.len() == before {
                return Err(EditError::NoSuchSound(id));
            }
        }
        Command::SetCues { scene, layer, cues } => edit_layers(scenes, scene, |layers| {
            let slot = layers
                .iter_mut()
                .find(|l| l.id() == layer)
                .ok_or(EditError::NoSuchLayer(layer))?;
            *slot = slot.clone().with_cues(cues)?;
            Ok(())
        })?,
        Command::UpdateLayer {
            scene,
            layer,
            change,
        } => edit_layers(scenes, scene, |layers| {
            let slot = layers
                .iter_mut()
                .find(|l| l.id() == layer)
                .ok_or(EditError::NoSuchLayer(layer))?;
            *slot = match change {
                LayerChange::Name(name) => slot.clone().with_name(name),
                LayerChange::Visible(visible) => slot.clone().with_visible(visible),
                LayerChange::Locked(locked) => slot.clone().with_locked(locked),
                LayerChange::Mask(mask) => slot.clone().with_mask(mask),
                LayerChange::Guide(guide) => slot.clone().with_guide(guide),
                LayerChange::Hold(hold) => slot.clone().with_hold(hold),
                LayerChange::Reference(on) => slot.clone().with_reference(on),
                LayerChange::Outline(color) => slot.clone().with_outline(color),
                LayerChange::Parent(parent) => slot.clone().with_parent(parent),
                LayerChange::ViewOpacity(percent) => slot.clone().with_view_opacity(percent),
                LayerChange::Effects(graph) => slot.clone().with_effects(graph),
                LayerChange::Blend(blend) => slot.clone().with_blend(blend),
                LayerChange::Link(link) => slot.clone().with_link(link),
                LayerChange::Raster(raster) => slot.clone().with_raster(raster),
                LayerChange::Muted(muted) => slot.clone().with_muted(muted),
                LayerChange::Solo(solo) => slot.clone().with_solo(solo),
                LayerChange::Depth(depth) => slot.clone().with_depth(depth),
                LayerChange::DepthKeys(keys) => slot.clone().with_depth_keys(keys)?,
                LayerChange::Attached(attached) => slot.clone().with_attached(attached),
            };
            Ok(())
        })?,
        Command::RemoveLayer { scene, layer } => edit_layers(scenes, scene, |layers| {
            let before = layers.len();
            layers.retain(|l| l.id() != layer);
            if layers.len() == before {
                Err(EditError::NoSuchLayer(layer))
            } else {
                Ok(())
            }
        })?,
        Command::MoveLayer {
            scene,
            layer,
            index,
        } => edit_layers(scenes, scene, |layers| {
            let from = layers
                .iter()
                .position(|l| l.id() == layer)
                .ok_or(EditError::NoSuchLayer(layer))?;
            let moved = layers.remove(from);
            layers.insert(index.min(layers.len()), moved);
            Ok(())
        })?,
        Command::AddLayer { scene, layer } => {
            edit_layers(scenes, scene, |layers| {
                layers.push(layer);
                Ok(())
            })?;
        }
        Command::InsertSpan { scene, layer, span } => {
            edit_layer(scenes, scene, layer, |spans| {
                spans.push(span);
                Ok(())
            })?;
        }
        Command::RemoveSpan {
            scene,
            layer,
            start,
        } => {
            edit_layer(scenes, scene, layer, |spans| {
                let before = spans.len();
                spans.retain(|span| span.start() != start);
                if spans.len() == before {
                    Err(EditError::NoSuchSpan(start))
                } else {
                    Ok(())
                }
            })?;
        }
        Command::SetInstancePlayback {
            scene,
            layer,
            start,
            playback,
        } => {
            edit_layer(scenes, scene, layer, |spans| {
                let slot = spans
                    .iter_mut()
                    .find(|span| span.start() == start)
                    .ok_or(EditError::NoSuchSpan(start))?;
                let Content::Instance(instance) = slot.content() else {
                    return Err(EditError::NotAnInstance(start));
                };
                let content = Content::Instance(instance.clone().with_playback(playback));
                *slot = FrameSpan::new(slot.start(), slot.duration(), content).with_motion_of(slot);
                Ok(())
            })?;
        }
        Command::SetKeyframeInterpolation {
            scene,
            layer,
            start,
            interp,
        } => edit_layer(scenes, scene, layer, |spans| {
            let slot = spans
                .iter_mut()
                .find(|span| span.start() == start)
                .ok_or(EditError::NoSuchSpan(start))?;
            *slot = slot.clone().with_interp(interp);
            Ok(())
        })?,
        Command::SetKeyframeMark {
            scene,
            layer,
            start,
            mark,
        } => edit_layer(scenes, scene, layer, |spans| {
            let slot = spans
                .iter_mut()
                .find(|span| span.start() == start)
                .ok_or(EditError::NoSuchSpan(start))?;
            *slot = slot.clone().with_mark(mark);
            Ok(())
        })?,
        Command::SetShapeHints {
            scene,
            layer,
            start,
            hints,
        } => edit_layer(scenes, scene, layer, |spans| {
            let slot = spans
                .iter_mut()
                .find(|span| span.start() == start)
                .ok_or(EditError::NoSuchSpan(start))?;
            if hints.len() > flare_document::MAX_SHAPE_HINTS {
                return Err(EditError::TooManyHints);
            }
            if !hints.is_empty() && slot.tween() != flare_document::Tween::Shape {
                return Err(EditError::NotShapeTween(start));
            }
            *slot = slot
                .clone()
                .with_hints(hints)
                .map_err(|_| EditError::NotShapeTween(start))?;
            Ok(())
        })?,
    }
    Ok(())
}

fn edit_layers(
    scenes: &mut [Scene],
    scene_id: SceneId,
    edit: impl FnOnce(&mut Vec<Layer>) -> Result<(), EditError>,
) -> Result<(), EditError> {
    let scene = scenes
        .iter_mut()
        .find(|scene| scene.id() == scene_id)
        .ok_or(EditError::NoSuchScene(scene_id))?;
    // Edited in place: the layer list is copied once if a snapshot shares it, and the layers
    // themselves (their names, spans and shapes) stay shared.
    edit(scene.timeline_mut().layers_mut())
}

fn edit_layer(
    scenes: &mut [Scene],
    scene_id: SceneId,
    layer_id: LayerId,
    edit: impl FnOnce(&mut Vec<FrameSpan>) -> Result<(), EditError>,
) -> Result<(), EditError> {
    edit_layers(scenes, scene_id, |layers| {
        let slot = layers
            .iter_mut()
            .find(|layer| layer.id() == layer_id)
            .ok_or(EditError::NoSuchLayer(layer_id))?;
        let mut spans = slot.spans().to_vec();
        edit(&mut spans)?;
        // with_spans keeps the layer's name, visibility, lock and mask.
        *slot = slot.with_spans(spans)?;
        Ok(())
    })
}
