//! Separate eases for the parts of a classic tween, as Animate's Custom Ease has with "Use one
//! setting for all properties" off: the position, the rotation (with the slant), the scale and
//! the color each follow a curve of their own. A part without one follows the keyframe's own
//! ease (`FrameSpan::ease` or `FrameSpan::interp`).

use crate::SpanInterp;

/// A part of a classic tween that can ease on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TweenProperty {
    Position,
    /// The turn, and the slant with it.
    Rotation,
    Scale,
    /// The color effect.
    Color,
}

impl TweenProperty {
    pub const ALL: [Self; 4] = [Self::Position, Self::Rotation, Self::Scale, Self::Color];

    /// The name the command line, the MCP server and saved files use.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Position => "position",
            Self::Rotation => "rotation",
            Self::Scale => "scale",
            Self::Color => "color",
        }
    }

    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.name() == name)
    }
}

/// An ease per part of a classic tween; `None` for a part that follows the keyframe's own.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PropertyEases {
    pub position: Option<SpanInterp>,
    pub rotation: Option<SpanInterp>,
    pub scale: Option<SpanInterp>,
    pub color: Option<SpanInterp>,
}

impl PropertyEases {
    /// The ease of `property`, if it has its own.
    pub fn get(&self, property: TweenProperty) -> Option<SpanInterp> {
        match property {
            TweenProperty::Position => self.position,
            TweenProperty::Rotation => self.rotation,
            TweenProperty::Scale => self.scale,
            TweenProperty::Color => self.color,
        }
    }

    /// The same with `property` easing by `ease` (`None`: by the keyframe's own).
    #[must_use]
    pub fn with(mut self, property: TweenProperty, ease: Option<SpanInterp>) -> Self {
        *match property {
            TweenProperty::Position => &mut self.position,
            TweenProperty::Rotation => &mut self.rotation,
            TweenProperty::Scale => &mut self.scale,
            TweenProperty::Color => &mut self.color,
        } = ease;
        self
    }

    /// The same played backwards, as a reversed tween is: each curve mirrored.
    #[must_use]
    pub fn mirrored(self) -> Self {
        let m = |i: Option<SpanInterp>| i.map(|i| i.mirrored());
        Self {
            position: m(self.position),
            rotation: m(self.rotation),
            scale: m(self.scale),
            color: m(self.color),
        }
    }
}
