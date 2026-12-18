//! What a search asks for, and the text matching and colour helpers search and replace share.

use flare_core::{Rgba8, SymbolId};
use flare_document::MAX_FAMILY_CHARS;
use regex::{Regex, RegexBuilder};
use thiserror::Error;

/// Longest text to find, or to replace it with (characters).
pub const MAX_QUERY_CHARS: usize = 1_000;
/// Most a compiled pattern or its lazy DFA may take (bytes).
const REGEX_LIMIT: usize = 1 << 20;
/// Characters of context shown on each side of a text match.
pub(super) const CONTEXT: usize = 32;

/// Why a search or replacement could not be carried out.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum FindError {
    #[error("type something to find")]
    EmptyQuery,
    #[error("what to find is at most {MAX_QUERY_CHARS} characters")]
    QueryTooLong,
    #[error("that pattern is too large; make it simpler")]
    PatternTooLarge,
    #[error("that isn't a pattern: {0}")]
    BadPattern(String),
    #[error("a font is a family name")]
    BadFont,
    #[error("what to replace with is at most {MAX_QUERY_CHARS} characters")]
    ReplacementTooLong,
    #[error("there is no symbol with id {0:?}")]
    NoSuchSymbol(SymbolId),
    #[error("that match isn't there any more; search again")]
    NotThere,
    #[error("nothing matches")]
    NothingMatches,
    #[error("the replacement does not suit what is searched for")]
    WrongKind,
}

/// What is searched for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Text,
    Font,
    Color,
    Symbol,
}

impl Kind {
    pub const ALL: [Self; 4] = [Self::Text, Self::Font, Self::Color, Self::Symbol];

    pub fn key(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Font => "font",
            Self::Color => "color",
            Self::Symbol => "symbol",
        }
    }
}

/// A kind from its name (`color` or `colour`).
pub fn kind_from_key(key: &str) -> Option<Kind> {
    Kind::ALL
        .into_iter()
        .find(|kind| kind.key() == key || (key == "colour" && *kind == Kind::Color))
}

/// Where a search looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Scope {
    /// The current scene, and every symbol it uses (however deep).
    #[default]
    Scene,
    /// Every scene and every symbol in the library, used or not.
    Document,
}

/// A scope from its name.
pub fn scope_from_key(key: &str) -> Option<Scope> {
    match key {
        "scene" => Some(Scope::Scene),
        "document" => Some(Scope::Document),
        _ => None,
    }
}

/// A timeline of the document: a scene's, or a library symbol's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Where {
    /// The scene at this index in `Document::scenes()`.
    Scene(usize),
    Symbol(SymbolId),
}

/// The part of the document a hit is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Field {
    /// A text object's words.
    Text,
    /// A layer's name.
    LayerName,
    /// A text object's font family.
    Font,
    /// A shape's solid fill or gradient stop (or a text object's colour).
    Fill,
    /// A shape's outline colour.
    Stroke,
    /// A symbol instance.
    Instance,
}

impl Field {
    pub const ALL: [Self; 6] = [
        Self::Text,
        Self::LayerName,
        Self::Font,
        Self::Fill,
        Self::Stroke,
        Self::Instance,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::LayerName => "layer_name",
            Self::Font => "font",
            Self::Fill => "fill",
            Self::Stroke => "stroke",
            Self::Instance => "instance",
        }
    }
}

/// A field from its name.
pub fn field_from_key(key: &str) -> Option<Field> {
    Field::ALL.into_iter().find(|field| field.key() == key)
}

/// The text options of a text search, as the window holds them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TextOptions {
    pub match_case: bool,
    pub whole_word: bool,
    pub regex: bool,
}

/// What a query matches.
#[derive(Clone, Debug)]
pub enum Needle {
    Text {
        re: Regex,
        expand: bool,
    },
    /// A family name, trimmed and lower-cased.
    Font(String),
    /// Red, green and blue; alpha is ignored.
    Color([u8; 3]),
    Symbol(SymbolId),
}

/// A checked search.
#[derive(Clone, Debug)]
pub struct Query {
    pub(super) needle: Needle,
    pub(super) scope: Scope,
}

impl Query {
    /// A text search: plain text, a whole word, or a regular expression.
    pub fn text(text: &str, options: TextOptions, scope: Scope) -> Result<Self, FindError> {
        if text.is_empty() {
            return Err(FindError::EmptyQuery);
        }
        if text.chars().count() > MAX_QUERY_CHARS {
            return Err(FindError::QueryTooLong);
        }
        let body = if options.regex {
            text.to_string()
        } else {
            regex::escape(text)
        };
        let pattern = if options.whole_word {
            format!(r"\b(?:{body})\b")
        } else {
            body
        };
        let re = RegexBuilder::new(&pattern)
            .case_insensitive(!options.match_case)
            .size_limit(REGEX_LIMIT)
            .dfa_size_limit(REGEX_LIMIT)
            .nest_limit(64)
            .build()
            .map_err(|error| match error {
                regex::Error::CompiledTooBig(_) => FindError::PatternTooLarge,
                regex::Error::Syntax(syntax) => {
                    FindError::BadPattern(syntax.lines().last().unwrap_or("").trim().to_string())
                }
                _ => FindError::BadPattern(String::new()),
            })?;
        Ok(Self {
            needle: Needle::Text {
                re,
                expand: options.regex,
            },
            scope,
        })
    }

    /// A font search, by family name.
    pub fn font(family: &str, scope: Scope) -> Result<Self, FindError> {
        let key = family.trim();
        if key.is_empty() || key.chars().count() > MAX_FAMILY_CHARS {
            return Err(FindError::BadFont);
        }
        Ok(Self {
            needle: Needle::Font(key.to_lowercase()),
            scope,
        })
    }

    /// A colour search; only red, green and blue are compared.
    pub fn color(color: Rgba8, scope: Scope) -> Self {
        Self {
            needle: Needle::Color(rgb8(color)),
            scope,
        }
    }

    /// A symbol search: instances showing this symbol.
    pub fn symbol(symbol: SymbolId, scope: Scope) -> Self {
        Self {
            needle: Needle::Symbol(symbol),
            scope,
        }
    }

    pub fn kind(&self) -> Kind {
        match self.needle {
            Needle::Text { .. } => Kind::Text,
            Needle::Font(_) => Kind::Font,
            Needle::Color(_) => Kind::Color,
            Needle::Symbol(_) => Kind::Symbol,
        }
    }

    pub fn scope(&self) -> Scope {
        self.scope
    }
}

/// What hits are replaced with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum With {
    /// Text; `$1` and `${name}` insert groups when the search was a regular expression.
    Text(String),
    /// A font family.
    Font(String),
    /// A colour colouring every place, which keeps its own alpha.
    Color(Rgba8),
    /// The symbol whose instances replace the ones found.
    Symbol(SymbolId),
}

impl With {
    pub fn text(text: &str) -> Result<Self, FindError> {
        if text.chars().count() > MAX_QUERY_CHARS {
            return Err(FindError::ReplacementTooLong);
        }
        Ok(Self::Text(text.to_string()))
    }

    pub fn font(family: &str) -> Result<Self, FindError> {
        let family = family.trim();
        if family.is_empty() || family.chars().count() > MAX_FAMILY_CHARS {
            return Err(FindError::BadFont);
        }
        Ok(Self::Font(family.to_string()))
    }

    pub fn color(color: Rgba8) -> Self {
        Self::Color(color)
    }

    pub fn symbol(symbol: SymbolId) -> Self {
        Self::Symbol(symbol)
    }

    pub fn kind(&self) -> Kind {
        match self {
            Self::Text(_) => Kind::Text,
            Self::Font(_) => Kind::Font,
            Self::Color(_) => Kind::Color,
            Self::Symbol(_) => Kind::Symbol,
        }
    }
}

/// The red, green and blue of a colour.
pub(super) fn rgb8(color: Rgba8) -> [u8; 3] {
    [color.r, color.g, color.b]
}

/// `old`'s alpha with `rgb`'s colour.
pub(super) fn with_rgb(old: Rgba8, rgb: [u8; 3]) -> Rgba8 {
    Rgba8::new(rgb[0], rgb[1], rgb[2], old.a)
}

/// A colour as `#rrggbb`.
pub(super) fn hex(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

/// At most `limit` characters of `text`, with `…` when there were more.
pub(super) fn clip(text: &str, limit: usize) -> String {
    let mut out: String = text.chars().take(limit).collect();
    if text.chars().count() > limit {
        out.push('…');
    }
    out
}

/// `text` around byte range `start..end`, on one line, with `CONTEXT` characters on each side
/// and the match itself clipped.
pub(super) fn context(text: &str, start: usize, end: usize) -> String {
    let mut before: Vec<char> = text
        .get(..start)
        .unwrap_or("")
        .chars()
        .rev()
        .take(CONTEXT + 1)
        .collect();
    let cut = before.len() > CONTEXT;
    before.truncate(CONTEXT);
    let mut out = String::new();
    if cut {
        out.push('…');
    }
    out.extend(before.into_iter().rev());
    out.push_str(&clip(text.get(start..end).unwrap_or(""), 4 * CONTEXT));
    out.push_str(&clip(text.get(end..).unwrap_or(""), CONTEXT));
    out.replace(['\n', '\r', '\t'], " ")
}

/// `text` with the matches of `re` replaced by `with` (only the one starting at character
/// `only` when given); `None` when nothing matched.
pub(super) fn replace_text(
    re: &Regex,
    expand: bool,
    text: &str,
    with: &str,
    only: Option<usize>,
) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let (mut last, mut seen, mut ch, mut any) = (0usize, 0usize, 0usize, false);
    for caps in re.captures_iter(text) {
        let Some(matched) = caps.get(0) else {
            continue;
        };
        if matched.is_empty() {
            continue;
        }
        ch += text
            .get(seen..matched.start())
            .map_or(0, |between| between.chars().count());
        let this = ch;
        ch += matched.as_str().chars().count();
        seen = matched.end();
        if only.is_some_and(|start| start != this) {
            continue;
        }
        out.push_str(text.get(last..matched.start()).unwrap_or(""));
        if expand {
            caps.expand(with, &mut out);
        } else {
            out.push_str(with);
        }
        last = matched.end();
        any = true;
        if only.is_some() {
            break;
        }
    }
    if !any {
        return None;
    }
    out.push_str(text.get(last..).unwrap_or(""));
    Some(out)
}
