//! Publishes a Flare document as one self-contained HTML5 page that plays it on a canvas.
//!
//! Like the SWF, the page is *baked*: each frame is evaluated with the editor's own evaluator,
//! so tweens become per-frame matrices and symbols are flattened into their shapes. Each distinct
//! shape is written once as SVG path data, each distinct frame once, and the order the frames play
//! in as a list of indexes, so a drawing held for many frames costs one entry. The page draws with
//! the browser's `Path2D` and 2D canvas; it needs no library and no network. Its settings are the
//! ones Animate's HTML5 Canvas publish settings call Loop timeline, Center stage and Make
//! responsive. It has been checked by reading its data back and by running its player against a
//! stand-in canvas, not in every browser.

use std::collections::HashMap;
use std::fmt::Write as _;

use base64::Engine as _;
use flare_core::{ShapeId, SoundId};
use flare_document::{Cap, Document, GradientKind, Join, PathSegment, Shape, Spread};
use serde_json::{Value, json};

use crate::{Diagnostic, PublishError, Severity};

const PLAYER: &str = include_str!("player.js");

/// The most frames a page plays, so a long document cannot make an unbounded page.
const MAX_FRAMES: u64 = 100_000;
/// The most the page's data may take, in bytes.
pub const MAX_PAGE_BYTES: usize = 64 * 1024 * 1024;

/// What the page does; the names are Animate's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Html5Options {
    /// The page's title.
    pub title: String,
    /// Play again from the first frame after the last, instead of stopping on it.
    pub loop_timeline: bool,
    /// Put the stage in the middle of the browser window.
    pub center_stage: bool,
    /// Scale the stage to fit the browser window, keeping its proportions.
    pub responsive: bool,
}

impl Default for Html5Options {
    fn default() -> Self {
        Self {
            title: "Flare animation".to_owned(),
            loop_timeline: true,
            center_stage: true,
            responsive: false,
        }
    }
}

#[derive(Debug)]
pub struct PublishedHtml {
    pub html: String,
    /// Frames played, scene after scene.
    pub frames: u32,
    pub diagnostics: Vec<Diagnostic>,
}

/// A number the page reads back, kept short.
fn n(value: f64) -> Value {
    let rounded = (value * 10_000.0).round() / 10_000.0;
    // A whole number is written as one, so `1.0` does not take three characters.
    if rounded.fract() == 0.0 && rounded.abs() < 1.0e15 {
        json!(rounded as i64)
    } else {
        json!(rounded)
    }
}

fn color(c: flare_core::Rgba8) -> Value {
    json!([c.r, c.g, c.b, c.a])
}

/// The shape's outline as SVG path data.
fn path_data(shape: &Shape) -> String {
    let mut d = String::new();
    let point = |d: &mut String, p: &flare_core::DocumentPoint| {
        let v = p.as_vec();
        let _ = write!(d, " {} {}", n(v.x), n(v.y));
    };
    for segment in shape.path() {
        match segment {
            PathSegment::MoveTo(p) => {
                d.push('M');
                point(&mut d, p);
            }
            PathSegment::LineTo(p) => {
                d.push('L');
                point(&mut d, p);
            }
            PathSegment::CubicTo(a, b, c) => {
                d.push('C');
                point(&mut d, a);
                point(&mut d, b);
                point(&mut d, c);
            }
            PathSegment::Close => d.push('Z'),
        }
    }
    d
}

fn cap(cap: Cap) -> &'static str {
    match cap {
        Cap::Butt => "butt",
        Cap::Round => "round",
        Cap::Square => "square",
    }
}

fn join(join: Join) -> &'static str {
    match join {
        Join::Round => "round",
        Join::Bevel => "bevel",
        Join::Miter => "miter",
    }
}

/// What the page cannot paint as the document has it, found while the shapes are described.
#[derive(Default)]
struct FillFlags {
    pictures: bool,
    spread: bool,
}

/// What the page needs to paint a shape, or `None` for one that paints nothing.
fn describe(shape: &Shape, flags: &mut FillFlags) -> Option<Value> {
    let stroke = shape.stroke();
    if shape.fill_is_invisible() && stroke.is_none() {
        return None;
    }
    let mut out = json!({ "d": path_data(shape) });
    if shape.bitmap_fill().is_some() {
        flags.pictures = true;
    }
    if let Some(g) = shape.gradient().filter(|g| !g.is_invisible()) {
        let (from, to) = (g.from().as_vec(), g.to().as_vec());
        let radial = g.kind() == GradientKind::Radial;
        let geometry = if radial {
            vec![n(from.x), n(from.y), n((to - from).length())]
        } else {
            vec![n(from.x), n(from.y), n(to.x), n(to.y)]
        };
        if g.spread() != Spread::Pad {
            flags.spread = true;
        }
        let stops: Vec<Value> = g
            .stops()
            .iter()
            .map(|stop| json!([n(stop.offset()), color(stop.color())]))
            .collect();
        out["grad"] = json!({ "radial": radial, "geometry": geometry, "stops": stops });
    } else if shape.gradient().is_none() && shape.fill().a > 0 {
        out["fill"] = color(shape.fill());
    }
    if let Some(stroke) = stroke {
        out["stroke"] = json!([
            n(stroke.width()),
            color(stroke.color()),
            cap(stroke.cap()),
            join(stroke.join())
        ]);
    }
    Some(out)
}

/// The kind of audio a file holds, going by how it begins, or `None` for what a browser is not
/// expected to play.
fn audio_mime(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'A',
            b'V',
            b'E',
            ..,
        ] => Some("audio/wav"),
        [b'I', b'D', b'3', ..] | [0xFF, 0xFB | 0xF3 | 0xF2, ..] => Some("audio/mpeg"),
        [b'O', b'g', b'g', b'S', ..] => Some("audio/ogg"),
        [b'f', b'L', b'a', b'C', ..] => Some("audio/flac"),
        _ => None,
    }
}

fn matrix(m: glamx::DAffine2) -> [Value; 6] {
    m.to_cols_array().map(n)
}

fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c if c.is_control() && c != '\n' => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// JSON that is safe inside a `<script>` element: nothing in it can close the element or start
/// a comment, whatever the document's text held.
fn script_safe(json: &str) -> String {
    json.replace('<', "\\u003c")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

/// Publishes `document`, scene after scene, as an HTML5 page.
pub fn publish_html5(
    document: &Document,
    options: &Html5Options,
) -> Result<PublishedHtml, PublishError> {
    let mut diagnostics = Vec::new();
    let total: u64 = document
        .scenes()
        .iter()
        .map(|s| s.timeline().frame_count().max(1))
        .sum();
    if total > MAX_FRAMES {
        return Err(PublishError::TooManyFrames(total));
    }
    if document.scenes().len() > 1 {
        diagnostics.push(Diagnostic {
            severity: Severity::Warning,
            message: "the page plays one timeline, so the scenes were played one after another"
                .into(),
        });
    }
    diagnostics.extend(crate::effects_note(document, "an HTML5 page"));
    diagnostics.extend(crate::blend_note(document, "an HTML5 page"));
    diagnostics.extend(crate::width_note(document, "an HTML5 page"));
    diagnostics.push(Diagnostic {
        severity: Severity::Info,
        message: "frames were baked: tweens became per-frame positions and symbols were flattened"
            .into(),
    });

    let mut shapes: Vec<Value> = Vec::new();
    let mut known: HashMap<(ShapeId, u64), Option<usize>> = HashMap::new();
    let mut frames: Vec<Value> = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut seq: Vec<usize> = Vec::new();
    let mut flags = FillFlags::default();
    let mut index_of = |shape: &Shape, phase: u64, shapes: &mut Vec<Value>| -> Option<usize> {
        *known.entry((shape.id(), phase)).or_insert_with(|| {
            describe(&shape.outlined_for_export(), &mut flags).map(|value| {
                shapes.push(value);
                shapes.len() - 1
            })
        })
    };

    let mut sounds: Vec<Value> = Vec::new();
    let mut sound_index: HashMap<SoundId, Option<usize>> = HashMap::new();
    let mut cues: Vec<(u64, usize)> = Vec::new();

    for scene in document.scenes() {
        // Cues are in the scene's own frames; the page counts from the first scene's first frame.
        let offset = seq.len() as u64;
        for (_, cue) in scene.timeline().heard_cues() {
            let known = sound_index.entry(cue.sound).or_insert_with(|| {
                    let sound = document.sound(cue.sound)?;
                    let Some(mime) = audio_mime(sound.data()) else {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Warning,
                            message: format!(
                                "the sound \"{}\" is in a format a browser may not play, so it was left out",
                                sound.name()
                            ),
                        });
                        return None;
                    };
                    sounds.push(json!({
                        "name": sound.name(),
                        "mime": mime,
                        "data": base64::engine::general_purpose::STANDARD.encode(sound.data()),
                    }));
                    Some(sounds.len() - 1)
                });
            if let Some(index) = *known {
                cues.push((offset + u64::from(cue.start), index));
            }
        }
        let length = u32::try_from(scene.timeline().frame_count().max(1)).unwrap_or(u32::MAX);
        for frame in 0..length {
            let evaluated =
                flare_eval::evaluate_frame(document, scene.id(), frame).map_err(|e| {
                    PublishError::Evaluate {
                        frame: u32::try_from(seq.len()).unwrap_or(u32::MAX),
                        message: e.to_string(),
                    }
                })?;
            if !evaluated.bitmaps.is_empty() {
                return Err(PublishError::BitmapsUnsupported { frame });
            }
            let mut drawn: Vec<Value> = Vec::new();
            for item in &evaluated.shapes {
                let Some(index) = index_of(&item.shape, item.phase, &mut shapes) else {
                    continue;
                };
                let m = matrix(item.transform);
                let mut entry = vec![json!(index)];
                entry.extend(m);
                if !item.clips.is_empty() {
                    entry.push(json!(item.clips));
                }
                drawn.push(Value::Array(entry));
            }
            let mut clips: Vec<Value> = Vec::new();
            for region in &evaluated.clips {
                let mut members: Vec<Value> = Vec::new();
                for member in region {
                    let Some(index) = index_of(&member.shape, member.phase, &mut shapes) else {
                        continue;
                    };
                    let mut entry = vec![json!(index)];
                    entry.extend(matrix(member.transform));
                    members.push(Value::Array(entry));
                }
                clips.push(Value::Array(members));
            }
            let built = json!({ "shapes": drawn, "clips": clips });
            let key = built.to_string();
            let at = *seen.entry(key).or_insert_with(|| {
                frames.push(built);
                frames.len() - 1
            });
            seq.push(at);
        }
    }

    let stage = document.stage();
    let rate = document.frame_rate();
    let fps = rate.per_second();
    let data = json!({
        "w": stage.width(),
        "h": stage.height(),
        "fps": n(fps),
        "bg": color(stage.background()),
        "loop": options.loop_timeline,
        "responsive": options.responsive,
        "shapes": shapes,
        "frames": frames,
        "seq": seq,
        "sounds": sounds,
        "cues": cues,
    });
    if flags.pictures {
        diagnostics.push(Diagnostic {
            severity: Severity::Warning,
            message: "HTML5 pages do not write bitmap fills; a shape with one is written in its flat color".into(),
        });
    }
    if flags.spread {
        diagnostics.push(Diagnostic {
            severity: Severity::Warning,
            message: "a gradient's reflect or repeat spread is written as pad, which is all a canvas gradient does".into(),
        });
    }
    if !cues.is_empty() {
        diagnostics.push(Diagnostic {
            severity: Severity::Info,
            message: "the page waits for a click before it plays, because browsers keep a page silent until someone interacts with it".into(),
        });
    }
    let data = script_safe(&data.to_string());
    if data.len() > MAX_PAGE_BYTES {
        return Err(PublishError::PageTooLarge(MAX_PAGE_BYTES));
    }
    let background = stage.background();
    let centering = if options.center_stage {
        "display:flex;justify-content:center;align-items:center;"
    } else {
        ""
    };
    let html = format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>{title}</title>\n\
         <style>html,body{{margin:0;height:100%;background:#{r:02x}{g:02x}{b:02x}}}\
         body{{{centering}}}canvas{{display:block}}\
         #start{{position:fixed;inset:0;align-items:center;justify-content:center;\
         background:rgba(0,0,0,.45);color:#fff;font:600 18px sans-serif;cursor:pointer}}</style>\n</head>\n<body>\n\
         <canvas id=\"stage\"></canvas>\n\
         <div id=\"start\" style=\"display:none\">Click to play</div>\n\
         <script id=\"flare-data\" type=\"application/json\">{data}</script>\n\
         <script>\n{PLAYER}</script>\n</body>\n</html>\n",
        title = escape_html(&options.title),
        r = background.r,
        g = background.g,
        b = background.b,
    );
    Ok(PublishedHtml {
        html,
        frames: u32::try_from(seq.len()).unwrap_or(u32::MAX),
        diagnostics,
    })
}
