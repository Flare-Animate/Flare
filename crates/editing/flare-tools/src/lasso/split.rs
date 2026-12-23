//! A loop or box around part of merged drawing selects that part, as Animate's Selection tool
//! does with a shape that is not a drawing object: the drawing is cut along the loop, and the
//! pieces inside it are what is selected, to move, recolor or smooth on their own.

use emath::Pos2;
use flare_commands::Command;
use flare_core::SceneId;
use flare_document::{Content, Document};
use glamx::DVec2;

use crate::common::cut::{Cut, cut, inside};
use crate::common::{SpanRef, replace_span, scene_timeline};

/// The commands that cut the merged drawing at `frame` that `polygon` (stage points) partly
/// covers, on unlocked layers, into what is outside it and what is inside, as one step, with the
/// pieces inside, to select. `None` when the loop cuts no merged drawing: all of it is wholly in
/// or out, and selecting is as usual.
pub fn split_merged(
    document: &Document,
    scene: SceneId,
    frame: u32,
    polygon: &[Pos2],
) -> Option<(Vec<Command>, Vec<SpanRef>)> {
    if polygon.len() < 3 {
        return None;
    }
    let area = vec![
        polygon
            .iter()
            .map(|p| DVec2::new(f64::from(p.x), f64::from(p.y)))
            .collect::<Vec<_>>(),
    ];
    let timeline = scene_timeline(document, scene)?;
    let mut commands = Vec::new();
    let mut picked = Vec::new();
    for layer in timeline.layers().iter().filter(|l| !l.is_locked()) {
        let Some(span) = layer.span_at(frame) else {
            continue;
        };
        let mut elements = Vec::new();
        let mut inside_at = Vec::new();
        let mut split = false;
        for content in span.elements() {
            let Content::Shape(shape) = content else {
                elements.push(content.clone());
                continue;
            };
            if !shape.is_merged() {
                elements.push(content.clone());
                continue;
            }
            match cut(shape, &area) {
                // Wholly outside the loop, or wholly inside it (nothing would be left outside).
                Cut::Untouched => elements.push(content.clone()),
                Cut::Left(outside) if outside.is_empty() => {
                    inside_at.push(elements.len());
                    elements.push(content.clone());
                }
                Cut::Left(outside) => {
                    let within = inside(shape, &area);
                    if within.is_empty() {
                        elements.push(content.clone());
                        continue;
                    }
                    split = true;
                    elements.extend(outside.into_iter().map(Content::Shape));
                    for piece in within {
                        inside_at.push(elements.len());
                        elements.push(Content::Shape(piece));
                    }
                }
            }
        }
        if !split {
            continue;
        }
        let Ok(Some(new_span)) = span.with_elements(elements) else {
            continue;
        };
        let at = SpanRef {
            layer: layer.id(),
            start: span.start(),
            element: 0,
        };
        commands.extend(replace_span(scene, at, new_span));
        picked.extend(
            inside_at
                .into_iter()
                .map(|element| SpanRef { element, ..at }),
        );
    }
    (!commands.is_empty()).then_some((commands, picked))
}
