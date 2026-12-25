//! Find and Replace: the same `flare_editor::find` engine as `flare find` and the window.

use flare_core::SymbolId;
use flare_document::{Document, Shape, TextSource};
use flare_editor::find::{
    self, Hit, Query, ReplaceWhich, Scope, TextOptions, Where, With, kind_from_key, scope_from_key,
};
use rmcp::{handler::server::wrapper::Parameters, tool, tool_router};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::color::parse_color;
use crate::ops::apply;
use crate::params_find::{FindQuery, FindReplace, FindSearch};
use crate::server::{FlareServer, Outcome};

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

pub(crate) fn symbol_by_text(document: &Document, text: &str) -> Result<SymbolId, String> {
    if let Ok(uuid) = Uuid::parse_str(text) {
        let id = SymbolId::from_uuid(uuid);
        if document.symbol(id).is_some() {
            return Ok(id);
        }
        return Err(format!("there is no symbol with id {uuid}"));
    }
    let matches: Vec<SymbolId> = document
        .symbols()
        .iter()
        .filter(|symbol| symbol.name() == text)
        .map(|symbol| symbol.id())
        .collect();
    match matches.as_slice() {
        [id] => Ok(*id),
        [] => Err(format!("there is no symbol named {text:?}")),
        _ => Err(format!(
            "more than one symbol is named {text:?}; use its id"
        )),
    }
}

fn scope_of(args: &FindQuery) -> Result<Scope, String> {
    let scope = args.scope.as_deref().unwrap_or("scene");
    scope_from_key(scope)
        .ok_or_else(|| format!("unknown scope {scope:?}, expected scene or document"))
}

fn build_query(document: &Document, args: &FindQuery, scope: Scope) -> Result<Query, String> {
    let kind = args.kind.as_deref().unwrap_or("text");
    let kind = kind_from_key(kind)
        .ok_or_else(|| format!("unknown kind {kind:?}, expected text, font, color or symbol"))?;
    let options = TextOptions {
        match_case: args.match_case.unwrap_or(false),
        whole_word: args.whole_word.unwrap_or(false),
        regex: args.regex.unwrap_or(false),
    };
    let query = match kind {
        find::Kind::Text => Query::text(&args.query, options, scope),
        find::Kind::Font => Query::font(&args.query, scope),
        find::Kind::Color => Ok(Query::color(parse_color(&args.query)?, scope)),
        find::Kind::Symbol => Ok(Query::symbol(symbol_by_text(document, &args.query)?, scope)),
    };
    query.map_err(|error| error.to_string())
}

fn replacement_with(document: &Document, query: &Query, replacement: &str) -> Result<With, String> {
    let with = match query.kind() {
        find::Kind::Text => With::text(replacement),
        find::Kind::Font => With::font(replacement),
        find::Kind::Color => Ok(With::color(parse_color(replacement)?)),
        find::Kind::Symbol => Ok(With::symbol(symbol_by_text(document, replacement)?)),
    };
    with.map_err(|error| error.to_string())
}

#[tool_router(router = find_tools, vis = "pub(super)")]
impl FlareServer {
    #[tool(
        description = "Find text (in text objects and layer names), fonts, colors (fills, gradient stops and strokes) or symbol instances in the current scene and the symbols it uses, or across the whole document. Prints each hit's location, wording and surrounding text; read-only."
    )]
    fn find_search(&self, Parameters(args): Parameters<FindSearch>) -> Outcome {
        self.read(|state| {
            let document = state.session.document();
            let scope = scope_of(&args.find)?;
            let query = build_query(document, &args.find, scope)?;
            let scene = args.find.scene.unwrap_or(0) as usize;
            let found = find::search(document, scene, &query);
            let hits: Vec<Value> = found
                .hits
                .iter()
                .map(|hit| hit_json(document, hit))
                .collect();
            let scope_key = match scope {
                Scope::Scene => "scene",
                Scope::Document => "document",
            };
            Ok(json!({
                "kind": query.kind().key(),
                "scope": scope_key,
                "count": hits.len(),
                "truncated": found.truncated,
                "hits": hits,
            }))
        })
    }

    #[tool(
        description = "Replace what find_search finds with words, a font family, a color or a symbol, as one undo step (needs write access). Replaces every hit, or the one at `only` (its index in find_search). Returns how many places changed or were skipped, and why."
    )]
    fn find_replace(&self, Parameters(args): Parameters<FindReplace>) -> Outcome {
        self.write(args.expected_revision, |state| {
            let scope = scope_of(&args.find)?;
            let scene = args.find.scene.unwrap_or(0) as usize;
            let planned = {
                let document = state.session.document();
                let query = build_query(document, &args.find, scope)?;
                let with = replacement_with(document, &query, &args.replacement)?;
                let which = match args.only {
                    Some(index) => {
                        let found = find::search(document, scene, &query);
                        let hit = found.hits.get(index as usize).ok_or_else(|| {
                            format!(
                                "there is no hit at index {index} (the search found {})",
                                found.hits.len()
                            )
                        })?;
                        ReplaceWhich::Only(hit.target())
                    }
                    None => ReplaceWhich::All,
                };
                let mut reshape = |source: &TextSource, old: &Shape| {
                    if let Some(downloader) = &state.google_fonts {
                        flare_runtime::add_google_fonts(source.family(), &state.fonts, |name| {
                            downloader.fetch(name)
                        })?;
                    }
                    flare_runtime::text_shape(source, old.id(), old.fill(), &state.fonts)
                };
                find::replace(document, scene, &query, &with, which, &mut reshape)
                    .map_err(|error| error.to_string())?
            };
            let report = planned.report;
            let changed = !planned.commands.is_empty();
            let mut out = if changed {
                apply(state, planned.commands)?
            } else {
                json!({})
            };
            out["changed"] = json!(changed);
            out["replaced"] = json!(report.replaced);
            out["skipped"] = json!(report.skipped);
            out["notes"] = json!(report.notes);
            Ok(out)
        })
    }
}
