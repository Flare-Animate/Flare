//! The `.anicraft` file as AniCraft writes it: a JSON envelope (`format`, `version`, `generator`,
//! `paths`, `document`) around the document. Only the parts the importer reads are declared. serde
//! ignores the rest, so a newer file with extra fields still reads. Enums that the importer maps
//! by name are read as JSON values, so an unknown variant becomes a note, not a refusal.

use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::Value;

#[derive(Deserialize)]
pub struct Envelope {
    pub format: String,
    pub version: u32,
    /// The shared path table: each entry is SVG path data (`M0 0L10 0Q5 5 0 10Z`), and a shape
    /// names an entry by its index.
    #[serde(default)]
    pub paths: Vec<String>,
    /// Missing is refused by the caller; JSON `null` is an empty file.
    pub document: Option<Document>,
}

#[derive(Deserialize)]
pub struct Document {
    #[serde(default)]
    pub stage: Stage,
    #[serde(default)]
    pub scenes: Vec<Scene>,
    /// The timeline of files from before named scenes: it becomes a scene of its own.
    #[serde(default)]
    pub timeline: Option<Timeline>,
    #[serde(default)]
    pub library: Vec<Symbol>,
    #[serde(default)]
    pub bitmaps: Vec<Bitmap>,
    /// Counted, not read: sounds are not imported.
    #[serde(default)]
    pub sounds: Vec<IgnoredAny>,
}

#[derive(Deserialize)]
pub struct Stage {
    #[serde(default = "default_width")]
    pub width: u32,
    #[serde(default = "default_height")]
    pub height: u32,
    #[serde(default = "default_fps")]
    pub fps: f32,
    #[serde(default = "default_background")]
    pub background: Rgba,
}

impl Default for Stage {
    fn default() -> Self {
        Stage {
            width: default_width(),
            height: default_height(),
            fps: default_fps(),
            background: default_background(),
        }
    }
}

fn default_width() -> u32 {
    1280
}
fn default_height() -> u32 {
    720
}
fn default_fps() -> f32 {
    24.0
}
fn default_background() -> Rgba {
    Rgba {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    }
}

#[derive(Deserialize)]
pub struct Scene {
    pub name: String,
    #[serde(default)]
    pub timeline: Timeline,
}

#[derive(Default, Deserialize)]
pub struct Timeline {
    #[serde(default)]
    pub layers: Vec<Layer>,
}

#[derive(Deserialize)]
pub struct Layer {
    pub id: u64,
    pub name: String,
    /// `Normal`, `Guide`, `Mask`, `Folder`, `Camera` or `Armature`.
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub parent: Option<u64>,
    #[serde(default = "yes")]
    pub visible: bool,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub outline: bool,
    #[serde(default = "default_layer_color")]
    pub color: Rgba,
    #[serde(default)]
    pub keyframes: Vec<Keyframe>,
    /// Depth behind the stage in pixels (negative: in front); absent on the stage plane.
    #[serde(default)]
    pub depth: f32,
    /// Depth over time, sorted by frame: with keys, `depth` plays no part.
    #[serde(default)]
    pub depth_keys: Vec<DepthKey>,
    /// Attached to the camera: through it the layer stays where it is drawn on screen.
    #[serde(default)]
    pub attached: bool,
}

/// One depth key of a layer: the depth it has at a frame.
#[derive(Clone, Copy, Deserialize)]
pub struct DepthKey {
    pub frame: u32,
    pub depth: f32,
}

fn yes() -> bool {
    true
}

fn default_layer_color() -> Rgba {
    Rgba {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    }
}

#[derive(Deserialize)]
pub struct Keyframe {
    pub start: u32,
    pub duration: u32,
    #[serde(default)]
    pub elements: Vec<Element>,
    /// Read as a value: `null` or `{ "easing", "kind", ... }`.
    #[serde(default)]
    pub tween: Option<Value>,
    /// Counted, not read: motion paths are not imported.
    #[serde(default)]
    pub motion: Option<IgnoredAny>,
    /// The shape hints of the shape tween this keyframe starts, `a` first.
    #[serde(default)]
    pub hints: Vec<ShapeHint>,
    #[serde(default)]
    pub sound: Option<IgnoredAny>,
    #[serde(default)]
    pub script: Option<IgnoredAny>,
}

/// One shape hint: its point on this keyframe and the point on the next keyframe it becomes.
#[derive(Clone, Copy, Deserialize)]
pub struct ShapeHint {
    pub start: Point,
    pub end: Point,
}

#[derive(Clone, Copy, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Deserialize)]
pub struct Element {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub transform: Affine,
    pub kind: Value,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Affine {
    pub m: [f32; 6],
}

impl Default for Affine {
    fn default() -> Self {
        Affine {
            m: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

#[derive(Deserialize)]
pub struct Symbol {
    pub id: u64,
    pub name: String,
    #[serde(default)]
    pub kind: Option<Value>,
    pub timeline: Timeline,
}

#[derive(Deserialize)]
pub struct Bitmap {
    pub id: u64,
    pub name: String,
    pub width: u32,
    pub height: u32,
    /// The picture as PNG bytes, base64 encoded.
    pub png: String,
}

/// A shape's path: an index into the envelope's path table, or the path written in place.
#[derive(Deserialize)]
#[serde(untagged)]
pub enum PathRef {
    Table(u32),
    Inline(String),
}

/// The fields of a shape element the importer reads (its `kind` value).
#[derive(Deserialize)]
pub struct ShapeKind {
    pub path: PathRef,
    #[serde(default)]
    pub fill: Option<Value>,
    #[serde(default)]
    pub stroke: Option<Stroke>,
    #[serde(default)]
    pub merge: bool,
    /// AniCraft's Asset Warp (ADR 0079): the outline as drawn, and the pins that bend it.
    #[serde(default)]
    pub warp: Option<WarpWire>,
    /// AniCraft's Rectangle or Oval Primitive parameters, read by `primitive::primitive_of`.
    #[serde(default)]
    pub primitive: Option<Value>,
}

/// A warp on a shape: `rest` is the outline as drawn (the shape's own path is the bent one),
/// `shown` the fingerprint of that bent outline, and each pin a point as drawn and where it is now.
#[derive(Deserialize)]
pub struct WarpWire {
    pub rest: PathRef,
    #[serde(default = "default_warp_resolution")]
    pub resolution: u32,
    #[serde(default)]
    pub pins: Vec<PinWire>,
    pub shown: u64,
}

fn default_warp_resolution() -> u32 {
    12
}

#[derive(Deserialize)]
pub struct PinWire {
    pub rest: PointWire,
    pub at: PointWire,
}

#[derive(Deserialize)]
pub struct PointWire {
    pub x: f64,
    pub y: f64,
}

#[derive(Deserialize)]
pub struct Stroke {
    pub color: Rgba,
    pub width: f32,
    /// How the width varies along each subpath (AniCraft's width profile); absent for a uniform
    /// stroke, and in files written before profiles existed.
    #[serde(default)]
    pub profile: Option<Vec<WidthPointWire>>,
}

/// One width point of a profile: a position along the subpath and the half-width factors on each
/// side, as factors of the stroke's width.
#[derive(Deserialize)]
pub struct WidthPointWire {
    pub t: f32,
    pub left: f32,
    pub right: f32,
}
