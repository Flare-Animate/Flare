//! The names and labels of a Graphic's play modes, as the editor, the XFL and the project file use them.

use super::PlayMode;

impl PlayMode {
    pub const ALL: [Self; 5] = [
        Self::Loop,
        Self::PlayOnce,
        Self::SingleFrame,
        Self::LoopReverse,
        Self::PlayOnceReverse,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Loop => "Loop",
            Self::PlayOnce => "Play Once",
            Self::SingleFrame => "Single Frame",
            Self::LoopReverse => "Loop Reverse",
            Self::PlayOnceReverse => "Play Once Reverse",
        }
    }

    /// The name XFL and the project file use for it. The reverse names are the ones Animate
    /// writes in a `DOMSymbolInstance`'s `loop` attribute.
    pub fn name(self) -> &'static str {
        match self {
            Self::Loop => "loop",
            Self::PlayOnce => "play once",
            Self::SingleFrame => "single frame",
            Self::LoopReverse => "loop reverse",
            Self::PlayOnceReverse => "play once reverse",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.name() == name)
    }

    /// A mode from what a person or an agent typed: `Play Once`, `play-once` and `play_once` are
    /// one name. The command line and the MCP server both parse with this.
    pub fn parse(text: &str) -> Option<Self> {
        Self::from_name(&crate::normalize_name(text))
    }
}
