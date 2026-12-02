//! Where the interface drew each target this frame.

use std::collections::HashMap;

/// The most targets one frame registers, so a loop that registers per item cannot grow it.
const MAX_TARGETS: usize = 512;

/// A rectangle in screen points: left, top, right, bottom.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Rect {
    #[must_use]
    pub fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    #[must_use]
    pub fn width(&self) -> f32 {
        self.right - self.left
    }

    #[must_use]
    pub fn height(&self) -> f32 {
        self.bottom - self.top
    }

    /// Whether it has a size to light: finite, and not empty.
    #[must_use]
    pub fn is_usable(&self) -> bool {
        [self.left, self.top, self.right, self.bottom]
            .iter()
            .all(|v| v.is_finite())
            && self.width() > 0.0
            && self.height() > 0.0
    }
}

/// The widgets drawn so far this frame, by id. Cleared at the start of each frame; a widget not
/// drawn is simply absent.
#[derive(Debug, Default)]
pub struct Targets {
    map: HashMap<String, Rect>,
}

impl Targets {
    pub fn clear(&mut self) {
        self.map.clear();
    }

    /// Records where `id` was drawn. A rectangle with no size is ignored, and so is anything past
    /// the bound. The last registration of an id wins (a panel drawn twice shows its last).
    pub fn register(&mut self, id: &str, rect: Rect) {
        if rect.is_usable() && (self.map.len() < MAX_TARGETS || self.map.contains_key(id)) {
            self.map.insert(id.to_owned(), rect);
        }
    }

    #[must_use]
    pub fn get(&self, id: &str) -> Option<Rect> {
        self.map.get(id).copied()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.map.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}
