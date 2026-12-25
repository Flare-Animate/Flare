//! The ghosts of onion skin, kept between frames. A ghost is drawn once, tinted and faded, and
//! then taken from here while it stays in the range, so stepping the playhead draws only the
//! ghost that came into it. Each ghost is kept for the document it was drawn from, so an edit
//! (which makes a new document) draws the ghosts again, and the document is held so its address
//! is not reused by another while the ghosts are kept.

use std::any::Any;
use std::borrow::Cow;
use std::sync::Arc;

use flare_core::Rgba8;
use flare_eval::Frame;

use crate::render::{ghost_picture, render_viewport};
use crate::{Image, RenderError, Viewport};

/// Ghosts kept at once. The editor's range is at most 24 ghosts, so a full range fits.
pub const MAX_KEPT_GHOSTS: usize = 32;
/// Bytes of ghost pictures kept at once: 96 MiB, as much as the stage's own picture cache. At
/// 1280 x 720 a ghost is 3.7 MB, so a full range of 24 (88 MB) fits.
pub const MAX_KEPT_BYTES: usize = 96 * 1024 * 1024;

/// What a ghost picture depends on, beyond the document it was drawn from: what the frame
/// draws (its [`Frame::signature`]), how it is faded and tinted, and the view it is drawn into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct GhostKey {
    signature: u64,
    opacity: u32,
    tint: Option<Rgba8>,
    view: [u64; 4],
    size: [u32; 2],
}

impl GhostKey {
    fn new(
        signature: u64,
        opacity: f32,
        tint: Option<Rgba8>,
        viewport: &Viewport,
        width: u32,
        height: u32,
    ) -> Self {
        Self {
            signature,
            opacity: opacity.to_bits(),
            tint,
            view: [viewport.x, viewport.y, viewport.width, viewport.height].map(f64::to_bits),
            size: [width, height],
        }
    }
}

/// Counts of what the cache did, for tests and for measuring.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OnionCacheStats {
    /// Ghosts taken from the cache.
    pub hits: u64,
    /// Ghosts drawn.
    pub misses: u64,
    /// Ghost pictures kept.
    pub kept: usize,
    /// Bytes of the ghost pictures kept.
    pub bytes: usize,
}

/// Ghost pictures kept between frames, bounded by a count and by bytes; the least recently used
/// go first. Owned by whoever draws frames (a render worker), so it is not shared between threads.
#[derive(Clone)]
pub struct OnionCache {
    /// The document the kept ghosts were drawn from, with its address (held, so the address is
    /// not reused while the ghosts are kept). A ghost of another document is never taken.
    source: Option<(usize, Arc<dyn Any + Send + Sync>)>,
    /// Least recently used first.
    entries: Vec<(GhostKey, Image)>,
    bytes: usize,
    max_entries: usize,
    max_bytes: usize,
    hits: u64,
    misses: u64,
}

impl Default for OnionCache {
    fn default() -> Self {
        Self::with_limits(MAX_KEPT_GHOSTS, MAX_KEPT_BYTES)
    }
}

impl OnionCache {
    /// A cache keeping at most `max_entries` ghosts and `max_bytes` bytes of them. Zero entries
    /// keeps nothing, which draws every ghost as it did before there was a cache.
    pub fn with_limits(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            source: None,
            entries: Vec::new(),
            bytes: 0,
            max_entries,
            max_bytes,
            hits: 0,
            misses: 0,
        }
    }

    pub fn stats(&self) -> OnionCacheStats {
        OnionCacheStats {
            hits: self.hits,
            misses: self.misses,
            kept: self.entries.len(),
            bytes: self.bytes,
        }
    }

    /// Takes `source` as the document the ghosts are drawn from. Another document empties the
    /// cache: its ghosts are of a state the editor has moved on from, and the document is let go.
    fn adopt<S: Any + Send + Sync>(&mut self, source: &Arc<S>) {
        let address = Arc::as_ptr(source) as *const () as usize;
        if self
            .source
            .as_ref()
            .is_some_and(|(held, _)| *held == address)
        {
            return;
        }
        self.entries.clear();
        self.bytes = 0;
        let pin: Arc<dyn Any + Send + Sync> = source.clone();
        self.source = Some((address, pin));
    }

    /// The ghost for `key`: kept if it is, else drawn with `draw` and kept if it fits. A ghost
    /// larger than the whole byte budget is drawn and handed back without being kept.
    fn ghost(
        &mut self,
        key: GhostKey,
        draw: impl FnOnce() -> Result<Image, RenderError>,
    ) -> Result<Cow<'_, Image>, RenderError> {
        match self.entries.iter().position(|(held, _)| *held == key) {
            Some(index) => {
                self.hits += 1;
                // Most recently used goes last.
                let entry = self.entries.remove(index);
                self.entries.push(entry);
            }
            None => {
                self.misses += 1;
                let image = draw()?;
                let size = image.rgba().len();
                if self.max_entries == 0 || size > self.max_bytes {
                    return Ok(Cow::Owned(image));
                }
                self.bytes += size;
                self.entries.push((key, image));
                // The new ghost is last and fits the budget alone, so it is never the one dropped.
                while self.entries.len() > self.max_entries || self.bytes > self.max_bytes {
                    let (_, dropped) = self.entries.remove(0);
                    self.bytes -= dropped.rgba().len();
                }
            }
        }
        // The ghost is the last entry now, on both paths.
        let last = self.entries.len() - 1;
        Ok(Cow::Borrowed(&self.entries[last].1))
    }
}

/// [`crate::render_onion_viewport`] with the ghost pictures taken from `cache` when they are
/// kept for `source` (the document the frames were evaluated from), and kept when drawn. The
/// picture is the same as the uncached one, pixel for pixel.
pub fn render_onion_viewport_cached<S: Any + Send + Sync>(
    cache: &mut OnionCache,
    source: &Arc<S>,
    ghosts: &[(&Frame<'_>, f32, Option<Rgba8>)],
    current: &Frame<'_>,
    viewport: &Viewport,
    [width, height]: [u32; 2],
    background: Rgba8,
) -> Result<Image, RenderError> {
    if ghosts.is_empty() {
        return render_viewport(current, viewport, width, height, background);
    }
    cache.adopt(source);
    let empty = Frame::default();
    let mut image = render_viewport(&empty, viewport, width, height, background)?;
    for (frame, opacity, tint) in ghosts {
        let key = GhostKey::new(frame.signature(), *opacity, *tint, viewport, width, height);
        let ghost = cache.ghost(key, || {
            ghost_picture(frame, viewport, width, height, *opacity, *tint)
        })?;
        image.composite(&ghost)?;
    }
    image.composite(&render_viewport(
        current,
        viewport,
        width,
        height,
        Rgba8::TRANSPARENT,
    )?)?;
    Ok(image)
}
