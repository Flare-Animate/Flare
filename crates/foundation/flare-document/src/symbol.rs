//! Symbols, and the kinds Animate gives them.

use flare_core::SymbolId;

use crate::{Timeline, VideoSource};

/// What a symbol is, as in Animate. The kind is kept, edited, saved and exchanged through XFL. A
/// Graphic and a Movie Clip play their frames from the one the instance starts on, looping (a
/// movie clip has no clock of its own beyond that, and no scripts); a Button shows only its first
/// frame, the Up state, because the others need a pointer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SymbolKind {
    #[default]
    Graphic,
    MovieClip,
    Button,
}

/// Lower case, with runs of spaces, hyphens and underscores read as one space.
pub(crate) fn normalize_name(text: &str) -> String {
    text.split(|c: char| c.is_whitespace() || c == '-' || c == '_')
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

impl SymbolKind {
    pub const ALL: [Self; 3] = [Self::Graphic, Self::MovieClip, Self::Button];

    pub fn label(self) -> &'static str {
        match self {
            Self::Graphic => "Graphic",
            Self::MovieClip => "Movie Clip",
            Self::Button => "Button",
        }
    }

    /// The name XFL and the project file use for it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Graphic => "graphic",
            Self::MovieClip => "movie clip",
            Self::Button => "button",
        }
    }

    /// A kind from what a person or an agent typed: `Movie Clip`, `movie-clip`, `movie_clip` and
    /// `movie clip` are one name. The command line and the MCP server both parse with this.
    pub fn parse(text: &str) -> Option<Self> {
        Self::from_name(&normalize_name(text))
    }

    /// The kind a name stands for, or `None` for a name that is not one of the three.
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "graphic" => Self::Graphic,
            "movie clip" => Self::MovieClip,
            "button" => Self::Button,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Symbol {
    pub(crate) id: SymbolId,
    pub(crate) name: String,
    pub(crate) kind: SymbolKind,
    pub(crate) timeline: Timeline,
    /// Set when the symbol is a video's pictures, one to a frame.
    pub(crate) video: Option<VideoSource>,
}

impl Symbol {
    pub fn new(id: SymbolId, name: impl Into<String>, timeline: Timeline) -> Self {
        Self {
            id,
            name: name.into(),
            kind: SymbolKind::Graphic,
            timeline,
            video: None,
        }
    }

    pub fn id(&self) -> SymbolId {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// The same symbol under another name.
    #[must_use]
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    pub fn kind(&self) -> SymbolKind {
        self.kind
    }

    /// The same symbol as another kind.
    #[must_use]
    pub fn with_kind(mut self, kind: SymbolKind) -> Self {
        self.kind = kind;
        self
    }

    /// The same symbol (name and kind kept) with another timeline.
    #[must_use]
    pub fn with_timeline(mut self, timeline: Timeline) -> Self {
        self.timeline = timeline;
        self
    }

    pub fn timeline(&self) -> &Timeline {
        &self.timeline
    }
}
