//! Shape hints (Animate's shape hints): lettered points that steer a shape tween's morph.
//!
//! A hint belongs to the keyframe that starts the shape tween: a point on that keyframe's
//! outline and the point on the next keyframe's outline it becomes, both in the layer's own
//! space. The letter is the hint's place in the list (`a` first). Whether a point is *placed*
//! is never stored: it is placed while it lies on a shape's outline, which `flare_eval` checks
//! when it morphs. A hint is only ever a steer: an unplaced or half-placed hint changes nothing.

use flare_core::DocumentPoint;

/// Most hints a shape tween holds: one per letter, `a` to `z`.
pub const MAX_SHAPE_HINTS: usize = 26;

/// One shape hint: where it sits on the start keyframe and on the end keyframe, in layer space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShapeHint {
    start: DocumentPoint,
    end: DocumentPoint,
}

impl ShapeHint {
    pub fn new(start: DocumentPoint, end: DocumentPoint) -> Self {
        Self { start, end }
    }

    /// Where the hint sits on the start keyframe's outline (or near it).
    pub fn start(&self) -> DocumentPoint {
        self.start
    }

    /// Where the hint sits on the end keyframe's outline (or near it).
    pub fn end(&self) -> DocumentPoint {
        self.end
    }

    /// The same hint with its start point moved.
    #[must_use]
    pub fn with_start(self, start: DocumentPoint) -> Self {
        Self { start, ..self }
    }

    /// The same hint with its end point moved.
    #[must_use]
    pub fn with_end(self, end: DocumentPoint) -> Self {
        Self { end, ..self }
    }
}

/// The letter of hint `index` (`a` for the first). Past `z` it stays `z`, which a list never
/// reaches because [`MAX_SHAPE_HINTS`] stops it first.
pub fn hint_letter(index: usize) -> char {
    char::from(b'a' + index.min(25) as u8)
}

/// The index of the hint a letter names (`a` to `z`, either case), or `None`.
pub fn hint_index(letter: &str) -> Option<usize> {
    let mut chars = letter.chars();
    let c = chars.next()?.to_ascii_lowercase();
    if chars.next().is_some() || !c.is_ascii_lowercase() {
        return None;
    }
    Some(usize::from(c as u8 - b'a'))
}

/// Why a list of hints is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum HintError {
    #[error("a shape tween holds at most {MAX_SHAPE_HINTS} shape hints")]
    TooMany,
    #[error("shape hints belong to a shape tween")]
    NotShapeTween,
}
