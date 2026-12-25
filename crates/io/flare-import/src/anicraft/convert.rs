//! Turns a read AniCraft document into one batch of Flare commands: the stage and frame rate, the
//! library's symbols and bitmaps, then the scenes and their layers. Elements are converted in
//! `element.rs`; this file owns timelines, layers, keyframes and symbols.
//!
//! Mapping: a scene is a Flare scene; each layer keeps its name, visibility, lock, outline colour
//! and parent; a keyframe is a frame span whose element is the span's content. A keyframe that
//! holds several elements, and a group, are each a Graphic symbol placed by an instance, as the
//! Flash importers do with what a single frame cannot hold.

use std::collections::{HashMap, HashSet};
use std::num::NonZeroU32;

use flare_commands::Command;
use flare_core::{BitmapId, InstanceId, LayerId, Rgba8, SceneId, SymbolId, Transform2D};
use flare_document::{
    Content, FrameSpan, Instance, Layer, Scene, Symbol, SymbolKind, Timeline, Tween,
};
use glamx::DAffine2;
use serde_json::Value;

use super::path::Parsed;
use super::wire;
use crate::xfl::{Diagnostic, Severity};

/// Notes kept. A hostile file cannot make the report grow without bound.
pub(crate) const MAX_NOTES: usize = 1_000;
/// How deep groups and symbols may nest inside one another.
pub(crate) const MAX_NESTING: usize = 32;
/// The most layers one timeline may hold.
pub(crate) const MAX_LAYERS: usize = 4_096;
/// The most elements the file may hold, counted across every timeline and symbol.
pub(crate) const MAX_ELEMENTS: usize = 500_000;
/// The most library symbols a file may hold.
pub(crate) const MAX_SYMBOLS: usize = 10_000;

pub(crate) struct Converter<'a> {
    /// The envelope's path table, parsed; `None` where an entry could not be read.
    pub paths: &'a [Option<Parsed>],
    /// Library symbols, by their AniCraft id, with the Flare id each becomes.
    pub library: HashMap<u64, SymbolId>,
    /// Library bitmaps by their AniCraft id, for picture fills.
    pub bitmaps: HashMap<u64, BitmapId>,
    /// Pairs (user, used) of library symbols whose instance would close a loop; those instances
    /// are dropped rather than made into an invalid document.
    pub cyclic: HashSet<(u64, u64)>,
    /// The library symbol being converted, if any; a loop is judged from it.
    pub current: Option<u64>,
    pub commands: Vec<Command>,
    pub notes: Vec<Diagnostic>,
    pub elements: usize,
    pub nesting: usize,
    pub sounds: usize,
    /// Symbol names already used, so generated and library symbols never share one.
    pub names: HashSet<String>,
}

impl Converter<'_> {
    /// `base`, or `base 2`, `base 3`… when that name is taken.
    pub fn fresh_name(&mut self, base: &str) -> String {
        let mut name = base.to_owned();
        let mut n = 2;
        while !self.names.insert(name.clone()) {
            name = format!("{base} {n}");
            n += 1;
        }
        name
    }

    pub fn note(&mut self, severity: Severity, location: &str, message: impl Into<String>) {
        if self.notes.len() < MAX_NOTES {
            self.notes.push(Diagnostic {
                severity,
                location: location.to_owned(),
                message: message.into(),
            });
        }
    }

    /// The Flare layers of one timeline, bottom first, with parents that are earlier in the list.
    /// `scene` is whether the timeline is a scene's: only a scene holds a camera.
    pub fn timeline_layers(
        &mut self,
        layers: &[wire::Layer],
        location: &str,
        scene: bool,
    ) -> Vec<Layer> {
        if layers.len() > MAX_LAYERS {
            self.note(
                Severity::Unsupported,
                location,
                format!("only the first {MAX_LAYERS} layers are imported"),
            );
        }
        let mut made: Vec<Layer> = Vec::new();
        let mut ids: HashMap<u64, LayerId> = HashMap::new();
        let mut camera_seen = false;
        for src in layers.iter().take(MAX_LAYERS) {
            let here = format!("{location} › {}", src.name);
            let kind = src.kind.as_deref().unwrap_or("Normal");
            if kind == "Camera" {
                if !scene {
                    self.note(
                        Severity::Unsupported,
                        &here,
                        "a camera layer in a symbol is not imported; a symbol holds no camera",
                    );
                } else if let Some(layer) = self.camera_layer(src, &here, camera_seen) {
                    camera_seen = true;
                    made.push(layer);
                }
                continue;
            }
            if matches!(kind, "Armature" | "Guide") {
                self.note(
                    Severity::Unsupported,
                    &here,
                    format!("a {kind} layer is not imported"),
                );
                continue;
            }
            if kind == "Mask" {
                self.note(
                    Severity::Warning,
                    &here,
                    "a mask layer is imported as a normal layer; its masking is not kept",
                );
            }
            let id = LayerId::new();
            let parent = src.parent.and_then(|p| ids.get(&p).copied());
            if src.parent.is_some() && parent.is_none() {
                self.note(
                    Severity::Warning,
                    &here,
                    "its parent layer is not imported before it; it is placed at the top",
                );
            }
            let layer = if kind == "Folder" {
                Layer::new(id, src.name.clone(), Vec::new()).map(|l| l.with_folder(true))
            } else {
                let spans = self.spans(&src.keyframes, &here);
                Layer::new(id, src.name.clone(), spans)
            };
            let Ok(layer) = layer else {
                self.note(
                    Severity::Unsupported,
                    &here,
                    "its frames overlap or do not fit; the layer is not imported",
                );
                continue;
            };
            let layer = layer
                .with_parent(parent)
                .with_visible(src.visible)
                .with_locked(src.locked)
                .with_outline(src.outline.then(|| rgba8(src.color)));
            let layer = if kind == "Folder" {
                layer
            } else {
                self.depth_of(layer, src, &here)
            };
            ids.insert(src.id, id);
            made.push(layer);
        }
        made
    }

    /// The frame spans of one layer, one per keyframe that holds something.
    fn spans(&mut self, keyframes: &[wire::Keyframe], location: &str) -> Vec<FrameSpan> {
        let mut order: Vec<&wire::Keyframe> = keyframes.iter().collect();
        order.sort_by_key(|k| k.start);
        let mut spans = Vec::new();
        for key in order {
            let at = format!("{location} › frame {}", key.start + 1);
            if key.motion.is_some() {
                self.note(
                    Severity::Warning,
                    &at,
                    "a motion path is not imported; the keyframe keeps its place",
                );
            }
            if key.sound.is_some() {
                self.sounds += 1;
            }
            if key.script.is_some() {
                self.note(Severity::Unsupported, &at, "a frame script is not imported");
            }
            let Some(duration) = NonZeroU32::new(key.duration) else {
                self.note(Severity::Info, &at, "a keyframe of no length is skipped");
                continue;
            };
            let content = match key.elements.as_slice() {
                [] => None,
                [one] => self.element(one, &at),
                many => self.wrap(many, &at).map(|id| {
                    Content::Instance(Instance::new(InstanceId::new(), id, Transform2D::IDENTITY))
                }),
            };
            let Some(content) = content else { continue };
            let tween = tween_of(key.tween.as_ref(), &at, self);
            let hints = self.shape_hints(key, tween, &content, &at);
            let base = FrameSpan::new(key.start, duration, content).with_tween(tween);
            // Only a shape tween of at most MAX_SHAPE_HINTS hints gets them, so this keeps them.
            spans.push(base.clone().with_hints(hints).unwrap_or(base));
        }
        spans
    }

    /// The shape hints a keyframe carries, as the shape tween it starts takes them: a hint on a
    /// keyframe that starts no shape tween, or on one whose content is not a single shape, cannot
    /// steer anything and is reported; past the last letter, the rest are reported.
    fn shape_hints(
        &mut self,
        key: &wire::Keyframe,
        tween: Tween,
        content: &Content,
        location: &str,
    ) -> Vec<flare_document::ShapeHint> {
        if key.hints.is_empty() {
            return Vec::new();
        }
        if tween != Tween::Shape {
            self.note(
                Severity::Warning,
                location,
                "shape hints steer a shape tween, and this keyframe starts none; they are not imported",
            );
            return Vec::new();
        }
        if !matches!(content, Content::Shape(_)) {
            self.note(
                Severity::Warning,
                location,
                "shape hints need a single shape, and this keyframe holds something else; they are not imported",
            );
            return Vec::new();
        }
        if key.hints.len() > flare_document::MAX_SHAPE_HINTS {
            self.note(
                Severity::Warning,
                location,
                format!(
                    "a shape tween holds at most {} shape hints; the rest are not imported",
                    flare_document::MAX_SHAPE_HINTS
                ),
            );
        }
        let mut out = Vec::new();
        for hint in key.hints.iter().take(flare_document::MAX_SHAPE_HINTS) {
            let (s, e) = (hint.start, hint.end);
            let finite = [s.x, s.y, e.x, e.y].iter().all(|v| v.is_finite());
            let point = |x: f64, y: f64| flare_core::DocumentPoint::new(x, y).ok();
            match (finite, point(s.x, s.y), point(e.x, e.y)) {
                (true, Some(start), Some(end)) => {
                    out.push(flare_document::ShapeHint::new(start, end));
                }
                _ => self.note(
                    Severity::Warning,
                    location,
                    "a shape hint with no position is not imported",
                ),
            }
        }
        if !out.is_empty() {
            self.note(
                Severity::Info,
                location,
                format!(
                    "{} shape hints are imported; they steer this shape tween",
                    out.len()
                ),
            );
        }
        out
    }

    /// Several elements of one keyframe, as a Graphic symbol: one layer for each, at its place.
    fn wrap(&mut self, elements: &[wire::Element], location: &str) -> Option<SymbolId> {
        if self.nesting >= MAX_NESTING {
            self.note(
                Severity::Unsupported,
                location,
                "it is nested too deeply to import",
            );
            return None;
        }
        self.nesting += 1;
        let mut layers = Vec::new();
        for (i, el) in elements.iter().enumerate() {
            let name = if el.name.is_empty() {
                format!("Element {}", i + 1)
            } else {
                el.name.clone()
            };
            if let Some(content) = self.element(el, &format!("{location} › {name}"))
                && let Ok(layer) = Layer::new(
                    LayerId::new(),
                    name,
                    vec![FrameSpan::new(0, NonZeroU32::MIN, content)],
                )
            {
                layers.push(layer);
            }
        }
        self.nesting -= 1;
        let id = SymbolId::new();
        let name = self.fresh_name("Frame contents");
        self.commands.push(Command::AddSymbol(Symbol::new(
            id,
            name,
            Timeline::new(layers),
        )));
        Some(id)
    }

    /// A group's members, as a Graphic symbol of their own timeline.
    pub fn group_symbol(
        &mut self,
        name: &str,
        members: &wire::Timeline,
        location: &str,
    ) -> Option<SymbolId> {
        if self.nesting >= MAX_NESTING {
            self.note(
                Severity::Unsupported,
                location,
                "it is nested too deeply to import",
            );
            return None;
        }
        self.nesting += 1;
        let layers = self.timeline_layers(&members.layers, location, false);
        self.nesting -= 1;
        let id = SymbolId::new();
        let name = self.fresh_name(name);
        self.commands.push(Command::AddSymbol(Symbol::new(
            id,
            name,
            Timeline::new(layers),
        )));
        Some(id)
    }

    /// A library symbol: its Flare id was made up front, so instances may name it in any order.
    pub fn library_symbol(&mut self, src: &wire::Symbol) {
        let Some(&id) = self.library.get(&src.id) else {
            return;
        };
        let location = format!("symbol {}", src.name);
        let previous = self.current.replace(src.id);
        let layers = self.timeline_layers(&src.timeline.layers, &location, false);
        self.current = previous;
        let kind = symbol_kind(src.kind.as_ref());
        let name = self.fresh_name(&src.name);
        let symbol = Symbol::new(id, name, Timeline::new(layers)).with_kind(kind);
        self.commands.push(Command::AddSymbol(symbol));
    }
}

/// The tween a keyframe starts. A classic tween becomes a linear one (its ease is not carried).
pub(super) fn tween_of(tween: Option<&Value>, location: &str, conv: &mut Converter<'_>) -> Tween {
    let Some(Value::Object(map)) = tween else {
        return Tween::None;
    };
    match map.get("kind").and_then(Value::as_str) {
        Some("Shape") => Tween::Shape,
        _ => {
            conv.note(
                Severity::Info,
                location,
                "a classic tween becomes a linear tween; its ease is not carried",
            );
            Tween::Linear
        }
    }
}

fn symbol_kind(kind: Option<&Value>) -> SymbolKind {
    match kind.and_then(Value::as_str) {
        Some("MovieClip") => SymbolKind::MovieClip,
        Some("Button") => SymbolKind::Button,
        _ => SymbolKind::Graphic,
    }
}

/// A colour from AniCraft's 0 to 1 floats, clamped and rounded to 8 bits.
pub(crate) fn rgba8(c: wire::Rgba) -> Rgba8 {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Rgba8::new(byte(c.r), byte(c.g), byte(c.b), byte(c.a))
}

pub(crate) fn affine(a: wire::Affine) -> DAffine2 {
    let m = a.m.map(f64::from);
    DAffine2::from_cols_array(&m)
}

/// The scene commands for each AniCraft scene, in order: the first scene already exists in the
/// base document, so only its layers are added; each further scene is added first.
pub(crate) fn scene_commands(
    conv: &mut Converter<'_>,
    scenes: &[(SceneId, &str, &[wire::Layer])],
) -> Vec<Command> {
    let mut out = Vec::new();
    for (id, name, layers) in scenes {
        if *id != scenes[0].0 {
            out.push(Command::AddScene(Scene::new(
                *id,
                *name,
                Timeline::new(Vec::new()),
            )));
        }
        for layer in conv.timeline_layers(layers, name, true) {
            out.push(Command::AddLayer { scene: *id, layer });
        }
    }
    out
}
