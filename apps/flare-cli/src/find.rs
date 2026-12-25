//! Finding and replacing text, fonts, colors and symbols in a project.

use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use clap::Args;
use flare_core::SymbolId;
use flare_document::Document;
use flare_editor::find::{
    self, Hit, Query, ReplaceWhich, Scope, TextOptions, Where, With, kind_from_key, scope_from_key,
};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::project;

#[derive(Args)]
pub(crate) struct FindArgs {
    pub path: PathBuf,
    /// What to find: text, font, color or symbol.
    #[arg(long, default_value = "text")]
    pub kind: String,
    /// The word or pattern, font family, color (RRGGBB or RRGGBBAA), or symbol id or name.
    #[arg(long)]
    pub query: String,
    /// Search the current scene and the symbols it uses (scene), or every scene and symbol
    /// in the library (document).
    #[arg(long, default_value = "scene")]
    pub scope: String,
    /// Zero-based index of the scene the search starts from.
    #[arg(long, default_value_t = 0)]
    pub scene: usize,
    /// Match case in a text search.
    #[arg(long)]
    pub match_case: bool,
    /// Match whole words only in a text search.
    #[arg(long)]
    pub whole_word: bool,
    /// Treat the query as a regular expression.
    #[arg(long)]
    pub regex: bool,
    /// Replace every hit with this instead, as one undo step and write the project.
    #[arg(long)]
    pub replace: Option<String>,
    /// Replace only the hit at this zero-based index of the search, as one undo step.
    #[arg(long)]
    pub only: Option<usize>,
    /// A font file (.ttf, .otf) to make known by its family name; repeatable.
    #[arg(long = "font-file")]
    pub font_files: Vec<PathBuf>,
    /// Do not download Google Fonts families the text names and this machine lacks.
    #[arg(long)]
    pub no_google_fonts: bool,
}

fn at_json(at: Where) -> Value {
    match at {
        Where::Scene(index) => json!({ "kind": "scene", "index": index }),
        Where::Symbol(id) => json!({ "kind": "symbol", "id": id.as_uuid() }),
    }
}

fn hit_json(document: &Document, hit: &Hit) -> Value {
    json!({
        "at": at_json(hit.at),
        "layer": hit.layer.as_uuid(),
        "layer_name": hit.layer_name(document),
        "frame": hit.frame,
        "element": hit.element,
        "field": hit.field.key(),
        "start": hit.start,
        "end": hit.end,
        "found": hit.found,
        "context": hit.context,
    })
}

/// Resolves a symbol id or exact library name.
pub(crate) fn symbol_by_text(document: &Document, text: &str) -> Result<SymbolId> {
    if let Ok(uuid) = Uuid::parse_str(text) {
        let id = SymbolId::from_uuid(uuid);
        if document.symbol(id).is_some() {
            return Ok(id);
        }
        bail!("there is no symbol with id {uuid}");
    }
    let matches: Vec<SymbolId> = document
        .symbols()
        .iter()
        .filter(|symbol| symbol.name() == text)
        .map(|symbol| symbol.id())
        .collect();
    match matches.as_slice() {
        [id] => Ok(*id),
        [] => bail!("there is no symbol named {text:?}"),
        _ => bail!("more than one symbol is named {text:?}; use its id"),
    }
}

fn build_query(
    document: &Document,
    args: &FindArgs,
    kind: find::Kind,
    scope: Scope,
) -> Result<Query> {
    let query = match kind {
        find::Kind::Text => Query::text(
            &args.query,
            TextOptions {
                match_case: args.match_case,
                whole_word: args.whole_word,
                regex: args.regex,
            },
            scope,
        )?,
        find::Kind::Font => Query::font(&args.query, scope)?,
        find::Kind::Color => Query::color(project::parse_color(&args.query)?, scope),
        find::Kind::Symbol => Query::symbol(symbol_by_text(document, &args.query)?, scope),
    };
    Ok(query)
}

fn build_with(document: &Document, kind: find::Kind, text: &str) -> Result<With> {
    Ok(match kind {
        find::Kind::Text => With::text(text)?,
        find::Kind::Font => With::font(text)?,
        find::Kind::Color => With::color(project::parse_color(text)?),
        find::Kind::Symbol => With::symbol(symbol_by_text(document, text)?),
    })
}

pub(crate) fn run(args: FindArgs) -> Result<Value> {
    let kind = kind_from_key(&args.kind).ok_or_else(|| {
        anyhow::anyhow!(
            "unknown kind {:?}, expected text, font, color or symbol",
            args.kind
        )
    })?;
    let scope = scope_from_key(&args.scope).ok_or_else(|| {
        anyhow::anyhow!("unknown scope {:?}, expected scene or document", args.scope)
    })?;
    if args.only.is_some() && args.replace.is_none() {
        bail!("--only is for replacing one hit; give --replace too");
    }
    let mut session = project::open_session(&args.path)?;
    let query = build_query(session.document(), &args, kind, scope)?;
    let Some(replacement) = args.replace.as_deref() else {
        let found = find::search(session.document(), args.scene, &query);
        let hits: Vec<Value> = found
            .hits
            .iter()
            .map(|hit| hit_json(session.document(), hit))
            .collect();
        return Ok(json!({
            "kind": kind.key(),
            "scope": args.scope,
            "count": hits.len(),
            "truncated": found.truncated,
            "hits": hits,
        }));
    };
    let with = build_with(session.document(), kind, replacement)?;
    let which = match args.only {
        Some(index) => {
            let found = find::search(session.document(), args.scene, &query);
            let hit = found.hits.get(index).ok_or_else(|| {
                anyhow::anyhow!(
                    "there is no hit at index {index} (the search found {})",
                    found.hits.len()
                )
            })?;
            ReplaceWhich::Only(hit.target())
        }
        None => ReplaceWhich::All,
    };
    let family = match &with {
        With::Font(family) => family.as_str(),
        _ => "",
    };
    let fonts = project::fonts_for(family, &args.font_files, !args.no_google_fonts)?;
    let mut reshape = |source: &flare_document::TextSource, old: &flare_document::Shape| {
        flare_runtime::text_shape(source, old.id(), old.fill(), &fonts)
    };
    let planned = find::replace(
        session.document(),
        args.scene,
        &query,
        &with,
        which,
        &mut reshape,
    )?;
    let changed = !planned.commands.is_empty();
    if changed {
        session
            .apply(planned.commands)
            .context("cannot apply the replacement")?;
        project::commit_session(&session, &args.path)?;
    }
    Ok(json!({
        "kind": kind.key(),
        "scope": args.scope,
        "changed": changed,
        "replaced": planned.report.replaced,
        "skipped": planned.report.skipped,
        "notes": planned.report.notes,
    }))
}
