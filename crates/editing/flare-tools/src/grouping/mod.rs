//! Grouping shapes into a symbol and breaking an instance back into its parts.

use std::num::NonZeroU32;

use flare_commands::Command;
use flare_core::{InstanceId, LayerId, SceneId, SymbolId, Transform2D};
use flare_document::{Content, Document, FrameSpan, Instance, Layer, Symbol, Timeline, Tween};

use crate::common::*;
use crate::library::{Registration, SymbolError, check_symbol_name};
use glamx::{DAffine2, DVec2};

/// Groups shapes into one symbol instance: two or more shape elements become the layers of a new
/// Graphic symbol, and one instance of it takes the place of the first element of `spans` in its
/// keyframe, at the same height in the stacking order. `None` when fewer than two of them are
/// shapes. The other elements leave their keyframes; a keyframe left with nothing goes.
pub fn group(
    document: &Document,
    scene: SceneId,
    spans: &[SpanRef],
) -> Option<(Vec<Command>, SymbolId)> {
    let mut shapes = Vec::new();
    for at in spans {
        match find_span(document, scene, *at)?.element(at.element)? {
            Content::Shape(shape) => shapes.push((*at, shape)),
            _ => return None,
        }
    }
    if shapes.len() < 2 {
        return None;
    }
    // The symbol keeps the stacking the stage shows: the topmost layer first, and within a
    // keyframe the last element (drawn on top) first.
    let order: Vec<_> = scene_timeline(document, scene)?
        .layers()
        .iter()
        .map(|l| l.id())
        .collect();
    shapes.sort_by_key(|(at, _)| {
        (
            order.iter().position(|id| *id == at.layer),
            at.start,
            std::cmp::Reverse(at.element),
        )
    });
    let layers: Vec<Layer> = shapes
        .iter()
        .enumerate()
        .map(|(i, (_, shape))| {
            let inner = FrameSpan::new(0, NonZeroU32::MIN, Content::Shape((*shape).clone()));
            Layer::new(LayerId::new(), format!("Layer {}", i + 1), vec![inner]).ok()
        })
        .collect::<Option<_>>()?;
    let symbol_id = SymbolId::new();
    let name = format!("Group {}", document.symbols().len() + 1);
    let symbol = Symbol::new(symbol_id, name, Timeline::new(layers));
    let top = shapes[0].0;
    let commands = into_instance(document, scene, spans, top, symbol, Transform2D::IDENTITY)?;
    Some((commands, symbol_id))
}

/// Convert to Symbol for several selected elements, as Animate does it: everything selected,
/// shapes, instances and pictures, goes into one new symbol of `kind`, on its one layer in the
/// stacking order the stage showed, and an instance of it takes the topmost one's place where
/// the rest stays put. The symbol's origin is the `registration` point of the box around all of
/// it. Refused as `NotAShape` when fewer than two elements are selected or one of them cannot go
/// into a symbol (a camera or a bone rig).
pub fn convert_many_to_symbol(
    document: &Document,
    scene: SceneId,
    spans: &[SpanRef],
    name: &str,
    kind: flare_document::SymbolKind,
    registration: Registration,
) -> Result<(Vec<Command>, SymbolId), SymbolError> {
    let name = check_symbol_name(document, name)?;
    let made = gather_into_symbol(document, scene, spans, name, kind, registration);
    made.ok_or(SymbolError::NotAShape)
}

fn gather_into_symbol(
    document: &Document,
    scene: SceneId,
    spans: &[SpanRef],
    name: String,
    kind: flare_document::SymbolKind,
    registration: Registration,
) -> Option<(Vec<Command>, SymbolId)> {
    let mut found = Vec::new();
    for at in spans {
        match find_span(document, scene, *at)?.element(at.element)? {
            content @ (Content::Shape(_) | Content::Instance(_) | Content::Bitmap(_)) => {
                found.push((*at, content));
            }
            _ => return None,
        }
    }
    if found.len() < 2 {
        return None;
    }
    let origin = found
        .iter()
        .filter_map(|(_, content)| content_bounds(document, content))
        .reduce(|a, b| a.union(b))
        .map_or(DVec2::ZERO, |b| {
            registration.point(
                DVec2::new(f64::from(b.min.x), f64::from(b.min.y)),
                DVec2::new(f64::from(b.max.x), f64::from(b.max.y)),
            )
        });
    let order: Vec<_> = scene_timeline(document, scene)?
        .layers()
        .iter()
        .map(|l| l.id())
        .collect();
    // Topmost first, as the stage stacks them.
    found.sort_by_key(|(at, _)| {
        (
            order.iter().position(|id| *id == at.layer),
            at.start,
            std::cmp::Reverse(at.element),
        )
    });
    let top = found[0].0;
    // The symbol's keyframe holds them bottom first.
    let elements: Vec<Content> = found
        .iter()
        .rev()
        .map(|(_, content)| fresh_content(content, DAffine2::from_translation(-origin)))
        .collect::<Option<_>>()?;
    let inner = FrameSpan::new(0, NonZeroU32::MIN, Content::Empty)
        .with_elements(elements)
        .ok()
        .flatten()?;
    let layer = Layer::new(LayerId::new(), "Layer 1", vec![inner]).ok()?;
    let symbol_id = SymbolId::new();
    let symbol = Symbol::new(symbol_id, name, Timeline::new(vec![layer])).with_kind(kind);
    let place = Transform2D::new(DAffine2::from_translation(origin)).ok()?;
    let commands = into_instance(document, scene, spans, top, symbol, place)?;
    Some((commands, symbol_id))
}

/// The commands that take `spans` off the stage and put an instance of `symbol` in place of
/// `top`, the rest of each keyframe kept, the symbol added before the instance needs it.
fn into_instance(
    document: &Document,
    scene: SceneId,
    spans: &[SpanRef],
    top: SpanRef,
    symbol: Symbol,
    place: Transform2D,
) -> Option<Vec<Command>> {
    let instance = Instance::new(InstanceId::new(), symbol.id(), place);
    let mut commands = Vec::new();
    let mut instance = Some(Content::Instance(instance));
    for group in by_span(spans) {
        let Some(first) = group.first() else {
            continue;
        };
        let span = find_span(document, scene, *first)?;
        let holds_top = group.contains(&top);
        let mut kept = Vec::new();
        for (i, content) in span.elements().enumerate() {
            let chosen = group.iter().any(|at| at.element == i);
            if holds_top && i == top.element {
                kept.extend(instance.take());
            } else if !chosen {
                kept.push(content.clone());
            }
        }
        // A single element is replaced by the instance the way a span always was: no motion.
        let rebuilt = match kept.len() {
            0 => None,
            1 if span.element_count() == 1 => Some(FrameSpan::new(
                span.start(),
                span.duration(),
                kept.remove(0),
            )),
            _ => span.with_elements(kept).ok()?,
        };
        commands.push(Command::RemoveSpan {
            scene,
            layer: first.layer,
            start: first.start,
        });
        if let Some(rebuilt) = rebuilt {
            commands.push(Command::InsertSpan {
                scene,
                layer: first.layer,
                span: rebuilt,
            });
        }
    }
    // The symbol must exist before the instance of it is inserted.
    let at = commands
        .iter()
        .position(|c| matches!(c, Command::InsertSpan { .. }))
        .unwrap_or(commands.len());
    commands.insert(at, Command::AddSymbol(symbol));
    Some(commands)
}

/// Replaces an instance with what its symbol shows on its first frame: every element of every
/// layer's artwork, with fresh identities, placed where the instance had it. Its drawings come out
/// as simple drawing (merged), so a group broken apart is a drawing to edit with the Selection, as
/// the studio asked; instances and bitmaps in it stay as they are. The parts go into
/// the instance's own keyframe in the stacking order the symbol had, in place of the instance.
/// `None` when the element is not an instance or its symbol shows nothing. When the keyframe
/// cannot hold several elements (it tweens), each part goes on a new layer.
pub fn break_apart(
    document: &Document,
    scene: SceneId,
    at: SpanRef,
) -> Option<(Vec<Command>, Vec<SpanRef>)> {
    let span = find_span(document, scene, at)?;
    let Content::Instance(instance) = span.element(at.element)? else {
        return None;
    };
    let symbol = document.symbol(instance.symbol())?;
    let matrix = instance.transform().as_affine();
    // (layer name, content) bottom layer first, each layer's own elements bottom first.
    let mut parts: Vec<(&str, Content)> = Vec::new();
    for layer in symbol.timeline().layers().iter().rev() {
        let Some(inner) = layer.span_at(0) else {
            continue;
        };
        for element in inner.elements() {
            if let Some(content) = fresh_content(element, matrix) {
                parts.push((layer.name(), as_simple_drawing(content)));
            }
        }
    }
    if parts.is_empty() {
        return None;
    }
    let mut elements: Vec<Content> = span.elements().cloned().collect();
    let tail = elements.split_off(at.element + 1);
    elements.pop();
    let first_new = elements.len();
    let count = parts.len();
    // A tweening keyframe is one object; its parts cannot share it.
    let direct = (span.tween() == Tween::None)
        .then(|| {
            span.with_elements(
                elements
                    .iter()
                    .cloned()
                    .chain(parts.iter().map(|(_, c)| c.clone()))
                    .chain(tail.iter().cloned())
                    .collect(),
            )
        })
        .and_then(|rebuilt| rebuilt.ok().flatten());
    if let Some(rebuilt) = direct.filter(|r| r.element_count() == span.element_count() - 1 + count)
    {
        let placed = (first_new..first_new + count)
            .map(|element| at.with_element(element))
            .collect();
        return Some((replace_span(scene, at, rebuilt), placed));
    }
    // The keyframe tweens, so its parts cannot share it: one new layer each, as before.
    let mut commands = remove_element(document, scene, at)?;
    let mut placed = Vec::new();
    for (name, content) in parts {
        let part = FrameSpan::new(span.start(), span.duration(), content);
        let (batch, spot) = new_layer_with(scene, name, part)?;
        commands.extend(batch);
        placed.push(spot);
    }
    Some((commands, placed))
}

/// A drawing as part of the layer's simple drawing (Animate's Merge Drawing); anything else as it
/// is.
fn as_simple_drawing(content: Content) -> Content {
    match content {
        Content::Shape(shape) => Content::Shape(shape.merged(true)),
        other => other,
    }
}

/// Break Apart on a drawing object: it becomes part of the layer's simple drawing, in the same
/// place in the stack. `None` when the element is not a drawing object (a shape already merged,
/// or not a shape at all).
pub fn merge_drawing_object(
    document: &Document,
    scene: SceneId,
    at: SpanRef,
) -> Option<Vec<Command>> {
    let Content::Shape(shape) = find_span(document, scene, at)?.element(at.element)? else {
        return None;
    };
    if shape.is_merged() {
        return None;
    }
    replace_element(
        document,
        scene,
        at,
        Content::Shape(shape.clone().merged(true)),
    )
}

/// Breaks apart every instance of `refs`, turns every drawing object of `refs` into simple
/// drawing, and takes apart every text of `refs` that is neither, as one list of commands. Returns where the parts are afterwards: an instance's parts take its
/// place in the stack, so the elements above it move up by one less than the parts it made.
/// `None` when nothing could be broken apart.
pub fn break_apart_many(
    document: &Document,
    scene: SceneId,
    refs: &[SpanRef],
) -> Option<(Vec<Command>, Vec<SpanRef>)> {
    let (commands, results) = each_element_with(document, refs, |doc, at| {
        if let Some((commands, parts)) = break_apart(doc, scene, at) {
            return Some((commands, (at, parts)));
        }
        // Text becomes plain outlines in the same place (a second Break Apart makes them simple
        // drawing).
        // A primitive first becomes a plain shape with the same outline; a second Break Apart
        // makes it simple drawing, as for any drawing object.
        let commands = crate::text::break_text_apart(doc, scene, at)
            .or_else(|| crate::primitive::break_apart(doc, scene, at))
            .or_else(|| merge_drawing_object(doc, scene, at))?;
        Some((commands, (at, vec![at])))
    })?;
    // Elements went from the highest index of a span to the lowest, so each break shifted
    // the ones already placed above it.
    let mut placed: Vec<(SpanRef, Vec<SpanRef>)> = Vec::new();
    for (at, parts) in results {
        let grew = parts.len().saturating_sub(1);
        for (_, earlier) in placed.iter_mut() {
            for part in earlier {
                if part.layer == at.layer && part.start == at.start && part.element > at.element {
                    part.element += grew;
                }
            }
        }
        placed.push((at, parts));
    }
    Some((commands, placed.into_iter().flat_map(|(_, p)| p).collect()))
}

#[cfg(test)]
mod tests;
