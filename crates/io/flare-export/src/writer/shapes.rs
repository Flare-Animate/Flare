//! Shapes as XFL edges and instances.

use crate::curves::{self, Point};
use flare_document::{Instance, PathSegment, Shape};

use super::*;

// ---- shapes ---------------------------------------------------------------------------

pub(super) fn twips(p: Point) -> Point {
    (p.0 * TWIPS_PER_PX, p.1 * TWIPS_PER_PX)
}

pub(super) fn pt(p: Point) -> String {
    format!("{} {}", num(p.0), num(p.1))
}

pub(super) struct Subpath {
    pub(super) edges: String,
}

/// Encodes a shape's path as XFL edge strings, one per subpath.
pub(super) fn encode_edges(shape: &Shape, approximated: &mut bool) -> Vec<Subpath> {
    let xy = |p: &flare_core::DocumentPoint| twips((p.as_vec().x, p.as_vec().y));
    let mut out: Vec<Subpath> = Vec::new();
    let mut current: Option<String> = None;
    let (mut start, mut at): (Point, Point) = ((0.0, 0.0), (0.0, 0.0));
    let flush = |current: &mut Option<String>, out: &mut Vec<Subpath>| {
        if let Some(edges) = current.take()
            && edges.contains(['|', '['])
        {
            out.push(Subpath { edges });
        }
    };
    for segment in shape.drawn_path().iter() {
        match segment {
            PathSegment::MoveTo(p) => {
                flush(&mut current, &mut out);
                (start, at) = (xy(p), xy(p));
                current = Some(format!("!{}", pt(start)));
            }
            PathSegment::LineTo(p) => {
                at = xy(p);
                if let Some(edges) = &mut current {
                    edges.push_str(&format!("|{}", pt(at)));
                }
            }
            PathSegment::CubicTo(a, b, c) => {
                let cubic = [at, xy(a), xy(b), xy(c)];
                let quads = curves::to_quads(cubic, CURVE_TOLERANCE_PX * TWIPS_PER_PX);
                if quads.len() > 1 || cubic_is_curved(cubic) {
                    *approximated = true;
                }
                if let Some(edges) = &mut current {
                    for (control, end) in quads {
                        edges.push_str(&format!("[{} {}", pt(control), pt(end)));
                    }
                }
                at = cubic[3];
            }
            PathSegment::Close => {
                if let Some(edges) = &mut current
                    && at != start
                {
                    edges.push_str(&format!("|{}", pt(start)));
                }
                flush(&mut current, &mut out);
                at = start;
            }
        }
    }
    flush(&mut current, &mut out);
    out
}

pub(super) fn cubic_is_curved(c: [Point; 4]) -> bool {
    let dx = c[3].0 - 3.0 * c[2].0 + 3.0 * c[1].0 - c[0].0;
    let dy = c[3].1 - 3.0 * c[2].1 + 3.0 * c[1].1 - c[0].1;
    dx.hypot(dy) > 1e-9
}

pub(super) fn write_shape(
    out: &mut Xml,
    shape: &Shape,
    place: &str,
    notes: &mut Vec<Diagnostic>,
    approximated: &mut bool,
    bitmaps: &[super::bitmaps::BitmapItem],
) {
    let fill = shape.flat_fill();
    if let Some(source) = shape.text() {
        // A text object goes back as the text field it came from, so its words stay editable.
        write_text(out, source, fill);
        return;
    }
    let bitmap = shape.bitmap_fill();
    let has_fill = fill.a > 0 || bitmap.is_some();
    if shape.warp().is_some() {
        notes.push(Diagnostic {
            severity: Severity::Info,
            location: place.to_owned(),
            message: "an Asset Warp was written as its bent outline; its pins are not kept".into(),
        });
    }
    if shape.width().is_some() && shape.outlined_for_export().width().is_some() {
        notes.push(Diagnostic {
            severity: Severity::Info,
            location: place.to_owned(),
            message: "a stroke that varies in width was written at its nominal width; its width points are not kept".into(),
        });
    }
    // A varying stroke is written as its outline, filled in the stroke's colour.
    let outlined = shape.outlined_for_export();
    let shape = outlined.as_ref();
    let stroke = shape.stroke();
    if !has_fill && stroke.is_none() {
        notes.push(Diagnostic {
            severity: Severity::Info,
            location: place.to_owned(),
            message: "an invisible shape (no fill, no stroke) was skipped".into(),
        });
        return;
    }
    // Animate marks a drawing object; a shape without the mark is its merged drawing.
    if shape.is_merged() {
        out.open("DOMShape", []);
    } else {
        out.open("DOMShape", [a("isDrawingObject", "true")]);
    }
    if has_fill {
        out.open("fills", []);
        out.open("FillStyle", [a("index", 1)]);
        let picture = bitmap
            .as_ref()
            .is_some_and(|b| super::bitmaps::write_fill(out, b, bitmaps));
        if !picture {
            if bitmap.is_some() {
                notes.push(Diagnostic {
                    severity: Severity::Warning,
                    location: place.to_owned(),
                    message: "a bitmap fill names a bitmap the library does not hold; it was written as a flat color".into(),
                });
            }
            match shape.gradient() {
                Some(gradient) if bitmap.is_none() => write_gradient(out, &gradient),
                _ => out.empty(
                    "SolidColor",
                    [a("color", hex(fill)), a("alpha", alpha(fill))],
                ),
            }
        }
        out.close("FillStyle");
        out.close("fills");
    }
    if let Some(stroke) = stroke {
        out.open("strokes", []);
        out.open("StrokeStyle", [a("index", 1)]);
        out.open(
            "SolidStroke",
            [
                a("weight", num(stroke.width())),
                a("caps", caps_name(stroke.cap())),
                a("joints", joints_name(stroke.join())),
            ],
        );
        out.open("fill", []);
        out.empty(
            "SolidColor",
            [
                a("color", hex(stroke.color())),
                a(
                    "alpha",
                    num(f64::from(stroke.color().a) / 255.0 * stroke.opacity()),
                ),
            ],
        );
        out.close("fill");
        out.close("SolidStroke");
        out.close("StrokeStyle");
        out.close("strokes");
    }
    out.open("edges", []);
    for subpath in encode_edges(shape, approximated) {
        let mut attrs = Vec::new();
        if has_fill {
            attrs.push(a("fillStyle1", 1));
        }
        if stroke.is_some() {
            attrs.push(a("strokeStyle", 1));
        }
        attrs.push(a("edges", subpath.edges));
        out.empty("Edge", attrs);
    }
    out.close("edges");
    out.close("DOMShape");
}

/// A text object as a static text field: its words, font and corner. The outline is not written,
/// since Animate draws the text from the field.
fn write_text(out: &mut Xml, source: &flare_document::TextSource, fill: flare_core::Rgba8) {
    let origin = source.origin().as_vec();
    out.open(
        "DOMStaticText",
        [a("left", num(origin.x)), a("top", num(origin.y))],
    );
    out.open("textRuns", []);
    out.open("DOMTextRun", []);
    out.open("textAttrs", []);
    out.empty(
        "DOMTextAttrs",
        [
            a("face", source.family()),
            a("size", num(f64::from(source.size()))),
            a("bold", source.bold()),
            a("italic", source.italic()),
            a("fillColor", hex(fill)),
            a("alpha", alpha(fill)),
        ],
    );
    out.close("textAttrs");
    // Animate writes a paragraph break as a carriage return.
    let words = source.text().replace('\n', "\r");
    out.raw(&format!(
        "<characters>{}</characters>",
        quick_xml::escape::escape(&words)
    ));
    out.close("DOMTextRun");
    out.close("textRuns");
    out.close("DOMStaticText");
}

// ---- timelines ------------------------------------------------------------------------

pub(super) fn write_instance(out: &mut Xml, instance: &Instance, names: &Names) {
    let [m_a, m_b, m_c, m_d, tx, ty] = instance.transform().as_affine().to_cols_array();
    let kind = names.kind(instance.symbol());
    let mut attrs = vec![a("libraryItemName", names.library_name(instance.symbol()))];
    if let Some(symbol_type) = xfl_symbol_type(kind) {
        attrs.push(a("symbolType", symbol_type));
    }
    // Only a graphic has a frame-loop setting.
    if kind == flare_document::SymbolKind::Graphic {
        let playback = instance.playback();
        attrs.push(a("loop", playback.mode.name()));
        attrs.push(a("firstFrame", playback.first_frame));
    }
    out.open("DOMSymbolInstance", attrs);
    out.open("matrix", []);
    out.empty(
        "Matrix",
        [
            a("a", num(m_a)),
            a("b", num(m_b)),
            a("c", num(m_c)),
            a("d", num(m_d)),
            a("tx", num(tx)),
            a("ty", num(ty)),
        ],
    );
    out.close("matrix");
    super::color::write_color(out, instance.color_effect());
    out.close("DOMSymbolInstance");
}

/// XFL's names for line ends (`none` is a flat end) and corners.
fn caps_name(cap: flare_document::Cap) -> &'static str {
    match cap {
        flare_document::Cap::Butt => "none",
        flare_document::Cap::Round => "round",
        flare_document::Cap::Square => "square",
    }
}

fn joints_name(join: flare_document::Join) -> &'static str {
    match join {
        flare_document::Join::Round => "round",
        flare_document::Join::Bevel => "bevel",
        flare_document::Join::Miter => "miter",
    }
}

/// The gradient as XFL has it: a `LinearGradient` or `RadialGradient` whose matrix (in pixels)
/// maps the 32768-unit gradient square onto the shape, with a `GradientEntry` for each stop. A
/// linear one runs from `from` (ratio 0) to `to` (ratio 1) along the matrix's x axis; a radial one
/// is centred on `from` and reaches `to` at ratio 1.
fn write_gradient(out: &mut Xml, gradient: &flare_document::Gradient) {
    use flare_document::{GradientKind, Spread};
    let (from, to) = (gradient.from().as_vec(), gradient.to().as_vec());
    let (tag, centre, axis) = match gradient.kind() {
        GradientKind::Linear => ("LinearGradient", (from + to) / 2.0, (to - from) / 32768.0),
        GradientKind::Radial => ("RadialGradient", from, (to - from) / 16384.0),
    };
    let mut attrs = Vec::new();
    match gradient.spread() {
        Spread::Pad => {}
        Spread::Reflect => attrs.push(a("spreadMethod", "reflect")),
        Spread::Repeat => attrs.push(a("spreadMethod", "repeat")),
    }
    out.open(tag, attrs);
    out.open("matrix", []);
    out.empty(
        "Matrix",
        [
            a("a", precise(axis.x)),
            a("b", precise(axis.y)),
            a("c", precise(-axis.y)),
            a("d", precise(axis.x)),
            a("tx", precise(centre.x)),
            a("ty", precise(centre.y)),
        ],
    );
    out.close("matrix");
    for stop in gradient.stops() {
        out.empty(
            "GradientEntry",
            [
                a("color", hex(stop.color())),
                a("alpha", alpha(stop.color())),
                a("ratio", num(stop.offset())),
            ],
        );
    }
    out.close(tag);
}

/// A matrix number with the digits the gradient square's 1/32768 scale needs.
pub(super) fn precise(value: f64) -> String {
    let text = format!("{value:.10}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text.is_empty() || text == "-0" {
        "0".to_owned()
    } else {
        text.to_owned()
    }
}
