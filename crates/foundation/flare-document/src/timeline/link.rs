//! Layer parenting, as Animate's: a layer that follows another moves, turns, scales, slants and
//! mirrors with the symbol instance on that layer, frame by frame, tween included, and its own
//! keyframes still move it on top.
//!
//! A link keeps the pose the followed layer's instance had when the link was made (its `bind`):
//! the follower is drawn through that instance's matrix now, undoing the bound one, so making the
//! link moves nothing, and every later change of the followed instance is passed on. A link to a
//! layer that is gone, or that comes back round to the follower, is drawn as no link.

use flare_core::{LayerId, Transform2D};

use super::*;

/// The deepest chain of layers following layers that is followed; past it a link is ignored.
pub const MAX_LINK_DEPTH: usize = 32;

/// Which layer a layer follows, and that layer's instance's pose when the link was made.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerLink {
    layer: LayerId,
    bind: Transform2D,
}

impl LayerLink {
    pub fn new(layer: LayerId, bind: Transform2D) -> Self {
        Self { layer, bind }
    }

    /// The layer followed.
    pub fn layer(&self) -> LayerId {
        self.layer
    }

    /// The followed layer's instance's matrix when the link was made.
    pub fn bind(&self) -> Transform2D {
        self.bind
    }
}

impl Layer {
    /// The same layer following `link`'s layer, or none with `None`.
    #[must_use]
    pub fn with_link(mut self, link: Option<LayerLink>) -> Self {
        self.link = link;
        self
    }

    /// The layer this one follows, if any.
    pub fn link(&self) -> Option<LayerLink> {
        self.link
    }
}

impl Timeline {
    /// Whether `layer` following `to` would make a loop: `to` is `layer`, or follows it, however
    /// far up.
    pub fn link_loops(&self, layer: LayerId, to: LayerId) -> bool {
        let mut at = Some(to);
        for _ in 0..=MAX_LINK_DEPTH {
            match at {
                Some(id) if id == layer => return true,
                Some(id) => {
                    at = self
                        .layers()
                        .iter()
                        .find(|l| l.id() == id)
                        .and_then(Layer::link)
                        .map(|link| link.layer());
                }
                None => return false,
            }
        }
        true
    }
}
