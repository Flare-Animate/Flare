//! What copied art needs from its own document's library when it is pasted into another one: the
//! symbols its instances show (and the symbols inside those), the pictures it draws and the
//! sounds that play in it. Pasting a symbol from one `.fla` into another brings the symbol along,
//! as Animate does, instead of refusing it as missing.
//!
//! Only what the target lacks is brought, keeping its identity, so pasting the same thing twice
//! brings it once. A picture the target already has (the same pixels under another identity) is
//! not added again: the pasted art and the symbols brought are pointed at the target's copy.

use std::collections::{HashMap, HashSet};

use flare_commands::Command;
use flare_core::{BitmapId, SoundId, SymbolId};
use flare_document::{BitmapInstance, Content, Document, FrameSpan, Layer, SoundCue, Timeline};

use crate::layers_to_symbol::MAX_NAME_CHARS;

/// The commands that bring what the pasted art needs into the target, and the pictures the art
/// must be pointed at instead of its own (see [`rebind_content`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Carried {
    /// Pictures and sounds first, then symbols, each after the symbols it shows: applied in
    /// order before the paste, every reference has something to point at.
    pub commands: Vec<Command>,
    /// A picture of the source the target already has, under the target's identity.
    pub same_picture: HashMap<BitmapId, BitmapId>,
}

impl Carried {
    pub fn is_empty(&self) -> bool {
        self.commands.is_empty() && self.same_picture.is_empty()
    }
}

/// What `target` lacks of `source`'s library for `contents` and the sounds of `cues` to be
/// pasted into it. Nothing when the target has it all (the art is pasted where it was copied).
pub fn carry<'a>(
    target: &Document,
    source: &Document,
    contents: impl IntoIterator<Item = &'a Content>,
    cues: impl IntoIterator<Item = &'a SoundCue>,
) -> Carried {
    let mut walk = Walk {
        target,
        source,
        seen: HashSet::new(),
        symbols: Vec::new(),
        bitmaps: Vec::new(),
        sounds: Vec::new(),
    };
    for content in contents {
        walk.content(content);
    }
    for cue in cues {
        walk.sound(cue.sound);
    }
    let mut out = Carried::default();
    for id in walk.bitmaps {
        let Some(bitmap) = source.bitmap(id) else {
            continue;
        };
        if let Some(here) = target
            .bitmaps()
            .iter()
            .find(|b| b.content_hash() == bitmap.content_hash())
        {
            out.same_picture.insert(id, here.id());
        } else {
            out.commands.push(Command::AddBitmap(bitmap.clone()));
        }
    }
    for id in walk.sounds {
        if let Some(sound) = source.sound(id) {
            out.commands.push(Command::AddSound(sound.clone()));
        }
    }
    let mut taken: HashSet<String> = target
        .symbols()
        .iter()
        .map(|s| s.name().to_owned())
        .collect();
    for id in walk.symbols {
        let Some(symbol) = source.symbol(id) else {
            continue;
        };
        // Two symbols of one name would be told apart only by their place in the library.
        let name = free_name(&taken, symbol.name());
        taken.insert(name.clone());
        let mut symbol = symbol.clone().with_name(name);
        if !out.same_picture.is_empty() {
            let layers = symbol
                .timeline()
                .layers()
                .iter()
                .map(|l| rebind_layer(l, &out.same_picture))
                .collect();
            symbol = symbol.with_timeline(Timeline::new(layers));
        }
        out.commands.push(Command::AddSymbol(symbol));
    }
    out
}

/// `content` with each picture `same` names drawn from the target's copy instead.
pub fn rebind_content(content: &Content, same: &HashMap<BitmapId, BitmapId>) -> Content {
    match content {
        Content::Bitmap(picture) => match same.get(&picture.bitmap()) {
            Some(here) => Content::Bitmap(
                BitmapInstance::new(picture.id(), *here, picture.transform())
                    .with_opacity(picture.opacity()),
            ),
            None => content.clone(),
        },
        _ => content.clone(),
    }
}

/// `span` with each picture `same` names drawn from the target's copy instead.
pub fn rebind_span(span: &FrameSpan, same: &HashMap<BitmapId, BitmapId>) -> FrameSpan {
    let mut span = span.clone();
    for index in 0..span.element_count() {
        if let Some(picture @ Content::Bitmap(_)) = span.element(index) {
            let swapped = rebind_content(picture, same);
            if let Some(next) = span.with_element(index, swapped) {
                span = next;
            }
        }
    }
    span
}

fn rebind_layer(layer: &Layer, same: &HashMap<BitmapId, BitmapId>) -> Layer {
    let spans = layer.spans().iter().map(|s| rebind_span(s, same)).collect();
    layer.with_spans(spans).unwrap_or_else(|_| layer.clone())
}

/// Gathers what the art reaches in the source and the target lacks, each once, a symbol after
/// those it shows.
struct Walk<'d> {
    target: &'d Document,
    source: &'d Document,
    seen: HashSet<SymbolId>,
    symbols: Vec<SymbolId>,
    bitmaps: Vec<BitmapId>,
    sounds: Vec<SoundId>,
}

impl Walk<'_> {
    fn content(&mut self, content: &Content) {
        match content {
            Content::Bitmap(picture) => self.bitmap(picture.bitmap()),
            Content::Shape(shape) => {
                if let Some(fill) = shape.bitmap_fill() {
                    self.bitmap(fill.bitmap());
                }
            }
            _ => {}
        }
        for instance in content.instances() {
            self.symbol(instance.symbol());
        }
    }

    fn symbol(&mut self, id: SymbolId) {
        if self.target.symbol(id).is_some() || !self.seen.insert(id) {
            return;
        }
        let Some(symbol) = self.source.symbol(id) else {
            return;
        };
        for layer in symbol.timeline().layers() {
            for content in layer.spans().iter().flat_map(FrameSpan::elements) {
                self.content(content);
            }
            for cue in layer.cues() {
                self.sound(cue.sound);
            }
        }
        // After the symbols it shows, so each is in the library before it is pointed at.
        self.symbols.push(id);
    }

    fn bitmap(&mut self, id: BitmapId) {
        if self.target.bitmap(id).is_none() && !self.bitmaps.contains(&id) {
            self.bitmaps.push(id);
        }
    }

    fn sound(&mut self, id: SoundId) {
        if self.target.sound(id).is_none() && !self.sounds.contains(&id) {
            self.sounds.push(id);
        }
    }
}

/// `base` if no symbol of the target has that name, else `base 2`, `base 3` and on.
fn free_name(taken: &HashSet<String>, base: &str) -> String {
    if !taken.contains(base) {
        return base.to_owned();
    }
    // Room for the number, within the longest name a symbol may have.
    let base: String = base.chars().take(MAX_NAME_CHARS - 8).collect();
    (2..=taken.len() + 2)
        .map(|n| format!("{base} {n}"))
        .find(|candidate| !taken.contains(candidate))
        .unwrap_or(base)
}

#[cfg(test)]
#[path = "carry_tests.rs"]
mod tests;
