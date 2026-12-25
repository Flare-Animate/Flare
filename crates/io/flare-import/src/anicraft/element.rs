//! One AniCraft element as Flare content: a shape (its path, paint and stroke), an instance of a
//! library symbol, or a group. Shapes are drawn in their timeline's space, so an element's
//! transform is baked into its points; an instance keeps its transform on the instance.

use flare_core::{DocumentPoint, InstanceId, ShapeId, Transform2D};
use flare_document::{
    BitmapFill, Content, Gradient, GradientKind, GradientStop, Instance, PathSegment, Shape,
    Spread, Stroke, WidthPoint, WidthProfile,
};
use glamx::{DAffine2, DVec2};
use serde_json::Value;

use super::convert::{Converter, affine, rgba8};
use super::path::{self, Cmd};
use super::wire::{self, PathRef, ShapeKind};
use crate::xfl::Severity;

impl Converter<'_> {
    /// The content of one element, or `None` (with a note) when it cannot be imported.
    pub fn element(&mut self, el: &wire::Element, location: &str) -> Option<Content> {
        self.elements += 1;
        if self.elements > super::convert::MAX_ELEMENTS {
            self.note(
                Severity::Unsupported,
                location,
                "the file holds too many elements; the rest are not imported",
            );
            return None;
        }
        let xf = affine(el.transform);
        let (variant, body) = match &el.kind {
            Value::String(s) => (s.as_str(), Value::Null),
            Value::Object(map) if map.len() == 1 => {
                let (k, v) = map.iter().next()?;
                (k.as_str(), v.clone())
            }
            _ => {
                self.note(
                    Severity::Unsupported,
                    location,
                    "an element of an unknown kind",
                );
                return None;
            }
        };
        match variant {
            "Shape" => match serde_json::from_value::<ShapeKind>(body) {
                Ok(shape) => self.shape(shape, xf, location),
                Err(e) => {
                    self.note(
                        Severity::Unsupported,
                        location,
                        format!("a shape that does not read: {e}"),
                    );
                    None
                }
            },
            "Symbol" => self.instance(&body, xf, location),
            "Group" => {
                let members: wire::Timeline = body
                    .get("members")
                    .cloned()
                    .map(serde_json::from_value)
                    .transpose()
                    .ok()?
                    .unwrap_or_default();
                let name = if el.name.is_empty() {
                    "Group"
                } else {
                    el.name.as_str()
                };
                let id = self.group_symbol(name, &members, location)?;
                Some(Content::Instance(Instance::new(
                    InstanceId::new(),
                    id,
                    Transform2D::new(xf).ok()?,
                )))
            }
            "Text" => {
                self.note(Severity::Unsupported, location, "text is not imported yet");
                None
            }
            "Camera" => {
                self.note(
                    Severity::Unsupported,
                    location,
                    "a camera element is not imported",
                );
                None
            }
            _ => {
                self.note(
                    Severity::Unsupported,
                    location,
                    "an element of an unknown kind",
                );
                None
            }
        }
    }

    fn instance(&mut self, body: &Value, xf: DAffine2, location: &str) -> Option<Content> {
        let symbol = body.get("symbol").and_then(Value::as_u64);
        let Some(source) = symbol else {
            self.note(
                Severity::Unsupported,
                location,
                "an instance with no symbol",
            );
            return None;
        };
        if let Some(filters) = body.get("filters").and_then(Value::as_array)
            && !filters.is_empty()
        {
            self.note(
                Severity::Unsupported,
                location,
                "filters on an instance are not imported",
            );
        }
        if let Some(blend) = body.get("blend").and_then(Value::as_str)
            && blend != "Normal"
        {
            self.note(
                Severity::Warning,
                location,
                format!("the {blend} blend mode is not imported"),
            );
        }
        if body
            .get("events")
            .and_then(Value::as_array)
            .is_some_and(|e| !e.is_empty())
        {
            self.note(
                Severity::Unsupported,
                location,
                "events on an instance are not imported",
            );
        }
        if self
            .current
            .is_some_and(|me| self.cyclic.contains(&(me, source)))
        {
            self.note(
                Severity::Unsupported,
                location,
                "an instance of a symbol that holds it would loop; it is not imported",
            );
            return None;
        }
        let Some(&target) = self.library.get(&source) else {
            self.note(
                Severity::Unsupported,
                location,
                format!("its symbol {source} is not in the library"),
            );
            return None;
        };
        let transform = Transform2D::new(xf).ok()?;
        Some(Content::Instance(Instance::new(
            InstanceId::new(),
            target,
            transform,
        )))
    }

    fn shape(&mut self, shape: ShapeKind, xf: DAffine2, location: &str) -> Option<Content> {
        let mut cmds = match shape.path {
            PathRef::Table(i) => match self.paths.get(i as usize) {
                Some(Some(cmds)) => cmds.clone(),
                _ => {
                    self.note(
                        Severity::Unsupported,
                        location,
                        format!("path {i} is not readable"),
                    );
                    return None;
                }
            },
            PathRef::Inline(data) => match path::parse(&data) {
                Ok(cmds) => cmds,
                Err(e) => {
                    self.note(Severity::Unsupported, location, e);
                    return None;
                }
            },
        };
        let m = xf.to_cols_array();
        path::transform(&mut cmds, m);
        let segments = to_segments(&cmds).ok()?;
        if shape.warp.is_some() {
            self.note(
                Severity::Warning,
                location,
                "a warped shape is kept as its plain outline",
            );
        }
        let primitive = match &shape.primitive {
            Some(value) => match super::primitive::primitive_of(value) {
                Ok(primitive) => Some(primitive),
                Err(message) => {
                    self.note(Severity::Warning, location, message);
                    None
                }
            },
            None => None,
        };
        let paint = shape
            .fill
            .as_ref()
            .map(|v| self.paint(v, xf, location))
            .unwrap_or(Paint::None);
        let fill_colour = match &paint {
            Paint::Solid(c) => *c,
            Paint::Gradient(_, first) => *first,
            _ => flare_core::Rgba8::new(0, 0, 0, 0),
        };
        let mut built = Shape::new(ShapeId::new(), segments, fill_colour).ok()?;
        built = built.merged(shape.merge);
        match paint {
            Paint::Gradient(gradient, _) => built = built.with_gradient(gradient),
            Paint::Bitmap(fill) => built = built.with_bitmap_fill(fill),
            _ => {}
        }
        if let Some(primitive) = primitive {
            // The parameters are kept only if the outline is the one they draw; a merged or warped
            // shape, or an outline that differs, stays as its plain outline, as in AniCraft.
            built = built.with_primitive(primitive);
            if built.live_primitive().is_none() {
                self.note(
                    Severity::Warning,
                    location,
                    "a primitive whose outline does not match its parameters is kept as its plain outline",
                );
            }
        }
        if let Some(stroke) = shape.stroke {
            // A stroke is drawn at the scale of its shape: its width follows the transform's scale.
            // Its width points are factors of that width, so they need no scaling.
            let scale = xf.matrix2.determinant().abs().sqrt();
            let width = f64::from(stroke.width) * scale;
            let profile = stroke.profile.as_ref().and_then(|points| {
                WidthProfile::new(
                    points
                        .iter()
                        .map(|p| WidthPoint::new(p.t, p.left, p.right))
                        .collect(),
                )
            });
            if width > 0.0 {
                match Stroke::new(width, rgba8(stroke.color)) {
                    Ok(stroke) => {
                        built = built.with_stroke(stroke);
                        if let Some(profile) = profile {
                            built = built.with_width(profile);
                        }
                    }
                    Err(e) => self.note(
                        Severity::Unsupported,
                        location,
                        format!("the stroke is not imported: {e}"),
                    ),
                }
            }
        }
        Some(Content::Shape(built))
    }

    fn paint(&mut self, value: &Value, xf: DAffine2, location: &str) -> Paint {
        let Some((variant, body)) = single_variant(value) else {
            self.note(Severity::Unsupported, location, "a fill of an unknown kind");
            return Paint::None;
        };
        match variant {
            "Solid" => match serde_json::from_value::<wire::Rgba>(body.clone()) {
                Ok(c) => Paint::Solid(rgba8(c)),
                Err(_) => Paint::None,
            },
            "Linear" => {
                let (Some(start), Some(end), Some(stops)) = (
                    vec2(body.get("start")),
                    vec2(body.get("end")),
                    stops(body.get("stops")),
                ) else {
                    self.note(
                        Severity::Unsupported,
                        location,
                        "a linear gradient that does not read",
                    );
                    return Paint::None;
                };
                let (from, to) = (xf.transform_point2(start), xf.transform_point2(end));
                self.gradient(
                    GradientKind::Linear,
                    from,
                    to,
                    spread(body),
                    &stops,
                    location,
                )
            }
            "Radial" => {
                let (Some(centre), Some(radius), Some(stops)) = (
                    vec2(body.get("center")),
                    body.get("radius").and_then(Value::as_f64),
                    stops(body.get("stops")),
                ) else {
                    self.note(
                        Severity::Unsupported,
                        location,
                        "a radial gradient that does not read",
                    );
                    return Paint::None;
                };
                if body
                    .get("focal")
                    .and_then(Value::as_f64)
                    .is_some_and(|f| f != 0.0)
                    || body.get("matrix").is_some_and(|m| !is_identity(m))
                {
                    self.note(
                        Severity::Warning,
                        location,
                        "a radial gradient's focus or matrix is not imported; it is drawn round",
                    );
                }
                let from = xf.transform_point2(centre);
                let to = xf.transform_point2(DVec2::new(centre.x + radius, centre.y));
                self.gradient(
                    GradientKind::Radial,
                    from,
                    to,
                    spread(body),
                    &stops,
                    location,
                )
            }
            "Bitmap" => {
                let Some(bitmap) = body.get("bitmap").and_then(Value::as_u64) else {
                    return Paint::None;
                };
                let Some(&id) = self.bitmaps.get(&bitmap) else {
                    self.note(
                        Severity::Unsupported,
                        location,
                        "a picture fill whose picture is not readable",
                    );
                    return Paint::None;
                };
                let matrix = body
                    .get("matrix")
                    .and_then(|m| serde_json::from_value::<wire::Affine>(m.clone()).ok())
                    .map(affine)
                    .unwrap_or(DAffine2::IDENTITY);
                let tiled = body.get("repeat").and_then(Value::as_bool).unwrap_or(false);
                let placed = xf * matrix;
                match Transform2D::new(placed)
                    .ok()
                    .and_then(|t| BitmapFill::new(id, t, tiled, true).ok())
                {
                    Some(fill) => Paint::Bitmap(fill),
                    None => {
                        self.note(
                            Severity::Unsupported,
                            location,
                            "a picture fill that cannot be placed",
                        );
                        Paint::None
                    }
                }
            }
            _ => {
                self.note(Severity::Unsupported, location, "a fill of an unknown kind");
                Paint::None
            }
        }
    }

    fn gradient(
        &mut self,
        kind: GradientKind,
        from: DVec2,
        to: DVec2,
        spread: Spread,
        stops: &[(f64, flare_core::Rgba8)],
        location: &str,
    ) -> Paint {
        let built: Result<Vec<GradientStop>, _> = stops
            .iter()
            .map(|&(offset, colour)| GradientStop::new(offset, colour))
            .collect();
        let (Ok(built), Ok(from), Ok(to)) = (
            built,
            DocumentPoint::new(from.x, from.y),
            DocumentPoint::new(to.x, to.y),
        ) else {
            self.note(
                Severity::Unsupported,
                location,
                "a gradient that cannot be placed",
            );
            return Paint::None;
        };
        match Gradient::new(kind, from, to, spread, &built) {
            Ok(gradient) => {
                let first = stops
                    .first()
                    .map(|s| s.1)
                    .unwrap_or(flare_core::Rgba8::new(0, 0, 0, 255));
                Paint::Gradient(gradient, first)
            }
            Err(e) => {
                self.note(
                    Severity::Unsupported,
                    location,
                    format!("a gradient that is not valid: {e}"),
                );
                Paint::None
            }
        }
    }
}

/// What a shape is filled with, once read.
enum Paint {
    None,
    Solid(flare_core::Rgba8),
    Gradient(Gradient, flare_core::Rgba8),
    Bitmap(BitmapFill),
}

/// The Flare path for AniCraft commands: quadratic curves were already made cubic.
fn to_segments(cmds: &[Cmd]) -> Result<Vec<PathSegment>, flare_core::NonFiniteCoordinate> {
    let point = |p: [f64; 2]| DocumentPoint::new(p[0], p[1]);
    cmds.iter()
        .map(|cmd| {
            Ok(match *cmd {
                Cmd::Move(p) => PathSegment::MoveTo(point(p)?),
                Cmd::Line(p) => PathSegment::LineTo(point(p)?),
                Cmd::Cubic(a, b, p) => PathSegment::CubicTo(point(a)?, point(b)?, point(p)?),
                Cmd::Close => PathSegment::Close,
            })
        })
        .collect()
}

fn single_variant(value: &Value) -> Option<(&str, &Value)> {
    match value {
        Value::Object(map) if map.len() == 1 => map.iter().next().map(|(k, v)| (k.as_str(), v)),
        _ => None,
    }
}

fn vec2(value: Option<&Value>) -> Option<DVec2> {
    let v = value?;
    let x = v.get("x")?.as_f64()?;
    let y = v.get("y")?.as_f64()?;
    Some(DVec2::new(x, y))
}

fn stops(value: Option<&Value>) -> Option<Vec<(f64, flare_core::Rgba8)>> {
    let list = value?.as_array()?;
    list.iter()
        .map(|s| {
            let offset = s.get("offset")?.as_f64()?;
            let colour: wire::Rgba = serde_json::from_value(s.get("color")?.clone()).ok()?;
            Some((offset, rgba8(colour)))
        })
        .collect()
}

fn spread(body: &Value) -> Spread {
    match body.get("spread").and_then(Value::as_str) {
        Some("Reflect") => Spread::Reflect,
        Some("Repeat") => Spread::Repeat,
        _ => Spread::Pad,
    }
}

fn is_identity(m: &Value) -> bool {
    let Ok(a) = serde_json::from_value::<wire::Affine>(m.clone()) else {
        return false;
    };
    a.m == [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]
}
