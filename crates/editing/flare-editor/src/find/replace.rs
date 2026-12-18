//! Turning a search and a replacement into one batch of commands, without touching the
//! document. Text is laid out again through the caller's callback, because this crate has no
//! font shaping; every other kind needs no callback.

use std::collections::HashSet;

use flare_commands::{Command, LayerChange};
use flare_core::{LayerId, SymbolId};
use flare_document::{
    Content, Document, FrameSpan, Gradient, GradientStop, Instance, Shape, TextSource,
    TextSourceError, Timeline,
};

use super::query::{
    Field, FindError, Needle, Query, Where, With, clip, replace_text, rgb8, with_rgb,
};
use super::search::{Hit, Target, search, timeline_of};

/// Longest layer name replacement (characters); longer results are skipped with a note.
const MAX_LAYER_NAME_CHARS: usize = 256;
/// Most notes a report carries; the rest are folded away.
const MAX_NOTES: usize = 16;
/// What is left out when an instance would make a symbol contain itself.
const BLOCKED_NOTE: &str = "an instance inside the symbol it would show (or one it uses) was left as it is: a symbol can't contain itself";

/// Which hits to replace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplaceWhich {
    /// Every hit, as one undo step.
    All,
    /// One hit, as [`search`] returned it.
    Only(Target),
}

/// What a replacement changed, skipped, and why.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReplaceReport {
    /// Places changed (a field in an element, or a layer name; once per place, however many
    /// matches in a text field it replaced).
    pub replaced: usize,
    pub skipped: usize,
    pub notes: Vec<String>,
}

/// A planned replacement: the commands to apply as one step, and its report.
#[derive(Clone, Debug, PartialEq)]
pub struct Replacement {
    pub commands: Vec<Command>,
    pub report: ReplaceReport,
}

/// What hits are replaced with, built from a validated [`With`].
#[allow(clippy::type_complexity)]
pub type Reshape<'a> = &'a mut dyn FnMut(&TextSource, &Shape) -> Result<Shape, String>;

/// Plans replacing `which` hits of `query` in `document` (searching from scene `scene`) with
/// `with`. The returned commands apply as one undo step; nothing is changed here.
///
/// `reshape` lays a [`TextSource`] out into a shape, with the old shape given for its identity
/// and fill; the result keeps the old shape's stroke, gradient and text source.
pub fn replace(
    document: &Document,
    scene: usize,
    query: &Query,
    with: &With,
    which: ReplaceWhich,
    reshape: Reshape<'_>,
) -> Result<Replacement, FindError> {
    if with.kind() != query.kind() {
        return Err(FindError::WrongKind);
    }
    if let With::Symbol(to) = with
        && document.symbol(*to).is_none()
    {
        return Err(FindError::NoSuchSymbol(*to));
    }
    let found = search(document, scene, query);
    let mut hits = found.hits;
    let only = match &which {
        ReplaceWhich::All => None,
        ReplaceWhich::Only(target) => {
            hits.retain(|hit| target.matches(hit));
            if hits.is_empty() {
                return Err(FindError::NotThere);
            }
            Some(target.start)
        }
    };
    if hits.is_empty() {
        return Err(FindError::NothingMatches);
    }
    let blocked: HashSet<SymbolId> = match with {
        With::Symbol(to) => reachable_from(document, *to),
        _ => HashSet::new(),
    };
    let mut planner = Planner {
        query,
        with,
        only,
        reshape,
        tally: Tally::default(),
    };
    let mut commands = Vec::new();
    for (at, group) in group_hits(hits) {
        if let Where::Symbol(id) = at
            && blocked.contains(&id)
        {
            planner.tally.skipped += places(&group);
            planner.tally.note(BLOCKED_NOTE.to_string());
            continue;
        }
        let Some(timeline) = timeline_of(document, at) else {
            continue;
        };
        let change = planner.modify_timeline(timeline, &group);
        match at {
            Where::Scene(index) => {
                let Some(scene) = document.scenes().get(index) else {
                    continue;
                };
                let scene_id = scene.id();
                for (layer, name) in change.renamed_layers {
                    commands.push(Command::UpdateLayer {
                        scene: scene_id,
                        layer,
                        change: LayerChange::Name(name),
                    });
                }
                for (layer, span) in &change.changed_spans {
                    commands.push(Command::RemoveSpan {
                        scene: scene_id,
                        layer: *layer,
                        start: span.start(),
                    });
                }
                for (layer, span) in change.changed_spans {
                    commands.push(Command::InsertSpan {
                        scene: scene_id,
                        layer,
                        span,
                    });
                }
            }
            Where::Symbol(id) => {
                if change.timeline != *timeline {
                    commands.push(Command::ReplaceSymbolTimeline {
                        symbol: id,
                        timeline: change.timeline,
                    });
                }
            }
        }
    }
    Ok(Replacement {
        commands,
        report: planner.tally.into_report(),
    })
}

/// Every symbol reachable from `root` through instances (the root included).
fn reachable_from(document: &Document, root: SymbolId) -> HashSet<SymbolId> {
    let mut seen = HashSet::new();
    let mut todo = vec![root];
    while let Some(id) = todo.pop() {
        if !seen.insert(id) {
            continue;
        }
        if let Some(symbol) = document.symbol(id) {
            for used in symbol.timeline().referenced_symbols() {
                if !seen.contains(&used) {
                    todo.push(used);
                }
            }
        }
    }
    seen
}

/// Hits grouped by the timeline they are in, keeping search order.
fn group_hits(hits: Vec<Hit>) -> Vec<(Where, Vec<Hit>)> {
    let mut groups: Vec<(Where, Vec<Hit>)> = Vec::new();
    for hit in hits {
        match groups.last_mut() {
            Some((at, list)) if *at == hit.at => list.push(hit),
            _ => groups.push((hit.at, vec![hit])),
        }
    }
    groups
}

/// The places in `hits`, each field of each element (or layer name) once.
fn places(hits: &[Hit]) -> usize {
    let mut seen = HashSet::new();
    hits.iter()
        .filter(|hit| seen.insert((hit.at, hit.layer, hit.frame, hit.element, hit.field)))
        .count()
}

/// What a replacement changed, skipped and noted.
#[derive(Default)]
struct Tally {
    replaced: usize,
    skipped: usize,
    notes: Vec<String>,
}

impl Tally {
    fn note(&mut self, note: String) {
        if self.notes.len() < MAX_NOTES && !self.notes.contains(&note) {
            self.notes.push(note);
        }
    }

    fn skip(&mut self, note: impl Into<String>) {
        self.skipped += 1;
        self.note(note.into());
    }

    fn into_report(self) -> ReplaceReport {
        ReplaceReport {
            replaced: self.replaced,
            skipped: self.skipped,
            notes: self.notes,
        }
    }
}

/// The timeline after edits, plus what changed for building scene commands.
struct TimelineChange {
    timeline: Timeline,
    renamed_layers: Vec<(LayerId, String)>,
    changed_spans: Vec<(LayerId, FrameSpan)>,
}

struct Planner<'a> {
    query: &'a Query,
    with: &'a With,
    /// The one text match to replace by its first character, for Replace.
    only: Option<usize>,
    reshape: Reshape<'a>,
    tally: Tally,
}

impl Planner<'_> {
    fn new_text(&self, text: &str) -> Option<String> {
        let Needle::Text { re, expand } = &self.query.needle else {
            return None;
        };
        let With::Text(with) = self.with else {
            return None;
        };
        replace_text(re, *expand, text, with, self.only)
    }

    /// Lays `source` out again as `old`'s replacement, keeping its paint. Counts the place.
    fn reshape(&mut self, old: &Shape, source: &TextSource) -> Option<Shape> {
        match (self.reshape)(source, old) {
            Ok(shaped) => {
                self.tally.replaced += 1;
                Some(shaped.with_text(source.clone()).painted_like(old))
            }
            Err(error) => {
                self.tally
                    .skip(format!("could not set the text: {}", clip(&error, 120)));
                None
            }
        }
    }

    fn modify_timeline(&mut self, timeline: &Timeline, hits: &[Hit]) -> TimelineChange {
        let mut layers = timeline.layers().to_vec();
        let mut renamed_layers = Vec::new();
        let mut changed_spans = Vec::new();
        for layer_slot in &mut layers {
            let layer_id = layer_slot.id();
            let layer_hits: Vec<&Hit> = hits.iter().filter(|hit| hit.layer == layer_id).collect();
            if layer_hits.is_empty() {
                continue;
            }
            let mut layer = layer_slot.clone();
            let mut layer_changed = false;
            if layer_hits.iter().any(|hit| hit.field == Field::LayerName)
                && let Some(name) = self.new_text(layer.name())
            {
                if name.trim().is_empty() {
                    self.tally.skip("a layer name can't be empty");
                } else if name.chars().count() > MAX_LAYER_NAME_CHARS {
                    self.tally.skip(format!(
                        "a layer name is at most {MAX_LAYER_NAME_CHARS} characters"
                    ));
                } else {
                    renamed_layers.push((layer_id, name.clone()));
                    layer = layer.with_name(name);
                    self.tally.replaced += 1;
                    layer_changed = true;
                }
            }
            let frames: HashSet<u32> = layer_hits.iter().filter_map(|hit| hit.frame).collect();
            let mut new_spans: Option<Vec<FrameSpan>> = None;
            let mut changed_starts: Vec<u32> = Vec::new();
            for span in layer.spans() {
                if !frames.contains(&span.start()) {
                    continue;
                }
                let span_hits: Vec<&Hit> = layer_hits
                    .iter()
                    .filter(|hit| hit.frame == Some(span.start()))
                    .copied()
                    .collect();
                let mut updated = span.clone();
                let mut span_changed = false;
                let mut indices: Vec<usize> =
                    span_hits.iter().filter_map(|hit| hit.element).collect();
                indices.sort_unstable();
                indices.dedup();
                for element_index in indices {
                    let fields: Vec<Field> = span_hits
                        .iter()
                        .filter(|hit| hit.element == Some(element_index))
                        .map(|hit| hit.field)
                        .collect();
                    let Some(content) = updated.element(element_index).cloned() else {
                        continue;
                    };
                    let replacement = match content {
                        Content::Shape(shape) => {
                            self.apply_shape(&shape, &fields).map(Content::Shape)
                        }
                        Content::Instance(instance) => self.apply_instance(&instance, &fields),
                        _ => None,
                    };
                    if let Some(replacement) = replacement {
                        match updated.with_element(element_index, replacement) {
                            Some(next) => {
                                updated = next;
                                span_changed = true;
                            }
                            None => self.tally.skip("a keyframe element could not be changed"),
                        }
                    }
                }
                if span_changed {
                    let list = new_spans.get_or_insert_with(|| layer.spans().to_vec());
                    if let Some(slot) = list.iter_mut().find(|s| s.start() == updated.start()) {
                        *slot = updated;
                        changed_starts.push(span.start());
                    }
                }
            }
            if let Some(list) = new_spans {
                match layer.with_spans(list.clone()) {
                    Ok(next) => {
                        layer = next;
                        layer_changed = true;
                        for span in list {
                            if changed_starts.contains(&span.start()) {
                                changed_spans.push((layer_id, span));
                            }
                        }
                    }
                    Err(_) => self
                        .tally
                        .skip("the layer's keyframes could not be changed"),
                }
            }
            if layer_changed {
                *layer_slot = layer;
            }
        }
        TimelineChange {
            timeline: Timeline::new(layers),
            renamed_layers,
            changed_spans,
        }
    }

    fn apply_shape(&mut self, old: &Shape, fields: &[Field]) -> Option<Shape> {
        let mut shape = old.clone();
        let mut changed = false;
        if fields.contains(&Field::Text)
            && let Some(source) = old.text()
            && let Some(text) = self.new_text(source.text())
        {
            if text.trim().is_empty() {
                self.tally
                    .skip("a text field can't be left empty (delete it instead)");
            } else {
                match TextSource::new(
                    text,
                    source.family(),
                    source.size(),
                    source.bold(),
                    source.italic(),
                    source.origin(),
                ) {
                    Ok(new_source) => {
                        if let Some(reshaped) = self.reshape(old, &new_source) {
                            shape = reshaped;
                            changed = true;
                        }
                    }
                    Err(TextSourceError::TooLong) => self.tally.skip(format!(
                        "a text field is at most {} characters",
                        flare_document::MAX_TEXT_CHARS
                    )),
                    Err(_) => self
                        .tally
                        .skip("a text field can't be left empty (delete it instead)"),
                }
            }
        }
        if fields.contains(&Field::Font)
            && let Some(source) = old.text()
            && let With::Font(family) = self.with
        {
            match TextSource::new(
                source.text(),
                family,
                source.size(),
                source.bold(),
                source.italic(),
                source.origin(),
            ) {
                Ok(new_source) => {
                    if let Some(reshaped) = self.reshape(old, &new_source) {
                        shape = reshaped;
                        changed = true;
                    }
                }
                Err(_) => self.tally.skip(format!(
                    "a font family is at most {} characters",
                    flare_document::MAX_FAMILY_CHARS
                )),
            }
        }
        if fields.contains(&Field::Fill)
            && let (Needle::Color(from), With::Color(to)) = (&self.query.needle, self.with)
        {
            match recolour_fill(&shape, *from, rgb8(*to)) {
                Ok(Some(next)) => {
                    shape = next;
                    self.tally.replaced += 1;
                    changed = true;
                }
                Ok(None) => self.tally.skip("a fill no longer matched"),
                Err(()) => self
                    .tally
                    .skip("a gradient's stops could not be recoloured"),
            }
        }
        if fields.contains(&Field::Stroke)
            && let (Needle::Color(from), With::Color(to)) = (&self.query.needle, self.with)
            && let Some(stroke) = shape.stroke()
        {
            if rgb8(stroke.color()) == *from {
                shape =
                    shape.restroked(Some(stroke.with_color(with_rgb(stroke.color(), rgb8(*to)))));
                self.tally.replaced += 1;
                changed = true;
            } else {
                self.tally.skip("a stroke no longer matched");
            }
        }
        changed.then_some(shape)
    }

    fn apply_instance(&mut self, instance: &Instance, fields: &[Field]) -> Option<Content> {
        if !fields.contains(&Field::Instance) {
            return None;
        }
        let With::Symbol(to) = self.with else {
            return None;
        };
        self.tally.replaced += 1;
        Some(Content::Instance(instance.clone().with_symbol(*to)))
    }
}

/// `shape` with every fill colour matching `from` changed to `to`, keeping each place's alpha;
/// `None` when it no longer has a matching fill.
fn recolour_fill(shape: &Shape, from: [u8; 3], to: [u8; 3]) -> Result<Option<Shape>, ()> {
    if let Some(gradient) = shape.gradient() {
        let mut matched = false;
        let mut stops = Vec::with_capacity(gradient.stops().len());
        for stop in gradient.stops() {
            let color = if rgb8(stop.color()) == from {
                matched = true;
                with_rgb(stop.color(), to)
            } else {
                stop.color()
            };
            stops.push(GradientStop::new(stop.offset(), color).map_err(|_| ())?);
        }
        if !matched {
            return Ok(None);
        }
        let rebuilt = Gradient::new(
            gradient.kind(),
            gradient.from(),
            gradient.to(),
            gradient.spread(),
            &stops,
        )
        .map_err(|_| ())?;
        return Ok(Some(shape.clone().with_gradient(rebuilt)));
    }
    if shape.bitmap_fill().is_some() {
        return Ok(None);
    }
    if rgb8(shape.fill()) == from {
        Ok(Some(shape.clone().with_fill(with_rgb(shape.fill(), to))))
    } else {
        Ok(None)
    }
}
