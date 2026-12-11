//! The SVG definitions of a gradient fill: a linear or radial gradient in the shape's own
//! coordinates, with each stop and the spread, so the file paints what the renderer does.

use std::fmt::Write as _;

use flare_document::{Gradient, GradientKind, Spread};

/// Writes the gradient element `id` into `defs`.
pub(crate) fn gradient_def(id: &str, gradient: &Gradient, defs: &mut String) {
    let (from, to) = (gradient.from().as_vec(), gradient.to().as_vec());
    let spread = match gradient.spread() {
        Spread::Pad => "pad",
        Spread::Reflect => "reflect",
        Spread::Repeat => "repeat",
    };
    match gradient.kind() {
        GradientKind::Linear => {
            writeln!(
                defs,
                r#"<linearGradient id="{id}" gradientUnits="userSpaceOnUse" x1="{}" y1="{}" x2="{}" y2="{}" spreadMethod="{spread}">"#,
                from.x, from.y, to.x, to.y
            )
            .ok();
        }
        GradientKind::Radial => {
            writeln!(
                defs,
                r#"<radialGradient id="{id}" gradientUnits="userSpaceOnUse" cx="{}" cy="{}" r="{}" spreadMethod="{spread}">"#,
                from.x,
                from.y,
                (to - from).length()
            )
            .ok();
        }
    }
    for stop in gradient.stops() {
        let color = stop.color();
        let opacity = f64::from(color.a) / 255.0;
        writeln!(
            defs,
            r#"<stop offset="{}" stop-color="{}" stop-opacity="{opacity}"/>"#,
            stop.offset(),
            hex(color)
        )
        .ok();
    }
    defs.push_str(match gradient.kind() {
        GradientKind::Linear => "</linearGradient>\n",
        GradientKind::Radial => "</radialGradient>\n",
    });
}

fn hex(color: flare_core::Rgba8) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r, color.g, color.b)
}
