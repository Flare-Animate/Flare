//! Edit › Find and Replace, as a panel: what to find (text, a font, a colour or a symbol), where
//! (the scene and the symbols it uses, or the whole document), the matches listed, and Replace This
//! or Replace All. A search is made here, as the command line makes it; a replacement is laid out
//! again on the text worker (`TextJob::FindReplace`), and its commands are one undo step when they
//! come back for the document they were made for. The engine is `flare_editor::find`.

use std::sync::Arc;

use egui::{ScrollArea, Ui};
use flare_core::{Rgba8, SymbolId};
use flare_document::Document;
use flare_editor::find::{
    self, Field, FindError, Hit, Kind, Query, ReplaceWhich, Replacement, Scope, TextOptions, With,
};
use flare_runtime::TextJob;
use flare_ui::chrome;

use crate::workspace::*;

/// The Find and Replace panel's fields, its last search and the replacement on its way.
#[derive(Default)]
pub(in crate::workspace) struct FindPanel {
    pub(in crate::workspace) kind: usize,
    pub(in crate::workspace) query: String,
    pub(in crate::workspace) with: String,
    match_case: bool,
    whole_word: bool,
    regex: bool,
    whole_document: bool,
    /// The last search's matches, and whether there were more than are listed.
    pub(in crate::workspace) hits: Option<(Vec<Hit>, bool)>,
    /// The match the user picked, which Replace This replaces.
    pub(in crate::workspace) picked: Option<usize>,
    /// The replacement on its way to the text worker.
    pending: Option<u64>,
}

const KINDS: [Kind; 4] = [Kind::Text, Kind::Font, Kind::Color, Kind::Symbol];

/// The symbol a name or an id names, in the document's library.
fn symbol_named(document: &Document, text: &str) -> Option<SymbolId> {
    let text = text.trim();
    if let Some(by_id) = document
        .symbols()
        .iter()
        .find(|s| s.id().as_uuid().to_string() == text)
    {
        return Some(by_id.id());
    }
    let mut named = document
        .symbols()
        .iter()
        .filter(|s| s.name().eq_ignore_ascii_case(text));
    match (named.next(), named.next()) {
        (Some(symbol), None) => Some(symbol.id()),
        _ => None,
    }
}

fn scope_of(whole_document: bool) -> Scope {
    if whole_document {
        Scope::Document
    } else {
        Scope::Scene
    }
}

impl Workspace {
    /// Why a search or replacement was refused, in the words of the interface.
    fn refusal_text(&self, error: &FindError) -> String {
        match error {
            FindError::EmptyQuery => tr!(self, "find-err-empty"),
            FindError::QueryTooLong => tr!(self, "find-err-query-long"),
            FindError::PatternTooLarge => tr!(self, "find-err-pattern-large"),
            FindError::BadPattern(reason) => tr!(self, "find-err-pattern", &[("reason", reason)]),
            FindError::BadFont => tr!(self, "find-err-font"),
            FindError::ReplacementTooLong => tr!(self, "find-err-replacement-long"),
            FindError::NoSuchSymbol(_) | FindError::NothingMatches => tr!(self, "find-err-nothing"),
            FindError::NotThere => tr!(self, "find-err-not-there"),
            FindError::WrongKind => tr!(self, "find-err-wrong-kind"),
        }
    }

    fn field_text(&self, field: Field) -> String {
        match field {
            Field::Text => tr!(self, "find-field-text"),
            Field::LayerName => tr!(self, "find-field-layer-name"),
            Field::Font => tr!(self, "find-field-font"),
            Field::Fill => tr!(self, "find-field-fill"),
            Field::Stroke => tr!(self, "find-field-stroke"),
            Field::Instance => tr!(self, "find-field-instance"),
        }
    }
}

impl Workspace {
    /// Draws the panel and handles what its buttons ask for.
    pub(crate) fn find_replace_panel(&mut self, ui: &mut Ui) {
        let kind = KINDS[self.find.kind.min(KINDS.len() - 1)];
        let labels = [
            tr!(self, "find-kind-text"),
            tr!(self, "find-kind-font"),
            tr!(self, "find-kind-color"),
            tr!(self, "find-kind-symbol"),
        ];
        let label_refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        let kind_choice = ui.push_id("find-kind", |ui| {
            chrome::segmented(ui, &label_refs, self.find.kind)
        });
        if let Some(choice) = kind_choice.inner {
            self.find.kind = choice;
            self.find.hits = None;
            self.find.picked = None;
        }
        ui.add_space(4.0);
        let what = tr!(self, "find-kind");
        ui.label(what);
        let hint = match kind {
            Kind::Color => tr!(self, "find-color-hint"),
            _ => String::new(),
        };
        ui.add(
            egui::TextEdit::singleline(&mut self.find.query)
                .hint_text(hint)
                .desired_width(f32::INFINITY),
        );
        let with_label = tr!(self, "find-replace-with");
        ui.label(with_label);
        ui.add(egui::TextEdit::singleline(&mut self.find.with).desired_width(f32::INFINITY));
        if kind == Kind::Text {
            let (match_case, whole_word, regex) = (
                tr!(self, "find-match-case"),
                tr!(self, "find-whole-word"),
                tr!(self, "find-regex"),
            );
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut self.find.match_case, match_case);
                ui.checkbox(&mut self.find.whole_word, whole_word);
                ui.checkbox(&mut self.find.regex, regex);
            });
        }
        let scope_labels = [
            tr!(self, "find-scope-scene"),
            tr!(self, "find-scope-document"),
        ];
        let scope_refs: Vec<&str> = scope_labels.iter().map(String::as_str).collect();
        let scope_index = usize::from(self.find.whole_document);
        let scope_choice = ui.push_id("find-scope", |ui| {
            chrome::segmented(ui, &scope_refs, scope_index)
        });
        if let Some(choice) = scope_choice.inner {
            self.find.whole_document = choice == 1;
            self.find.hits = None;
        }
        ui.horizontal(|ui| {
            if ui.button(tr!(self, "find-find")).clicked() {
                self.find_search();
            }
            let picked = self.find.picked.is_some();
            if ui
                .add_enabled(picked, egui::Button::new(tr!(self, "find-replace-one")))
                .clicked()
            {
                self.find_replace(false);
            }
            if ui.button(tr!(self, "find-replace-all")).clicked() {
                self.find_replace(true);
            }
        });
        if self.find.pending.is_some() {
            ui.weak(tr!(self, "find-working"));
        }
        self.find_results(ui);
    }

    fn find_results(&mut self, ui: &mut Ui) {
        // Taken out while drawn, so the rows are not copied each frame.
        let Some((hits, truncated)) = self.find.hits.take() else {
            return;
        };
        if hits.is_empty() {
            ui.weak(tr!(self, "find-nothing"));
        } else {
            let count = hits.len().to_string();
            ui.label(tr!(self, "find-hits", &[("count", &count)]));
            if truncated {
                ui.weak(tr!(self, "find-truncated", &[("count", &count)]));
            }
            ui.weak(tr!(self, "find-pick-hit"));
            ScrollArea::vertical().max_height(200.0).show_rows(
                ui,
                ui.text_style_height(&egui::TextStyle::Body),
                hits.len(),
                |ui, range| {
                    for index in range {
                        let hit = &hits[index];
                        let field = self.field_text(hit.field);
                        let shown = if hit.context.is_empty() {
                            &hit.found
                        } else {
                            &hit.context
                        };
                        // Each row has its own id, so equal rows do not share one.
                        let picked = self.find.picked == Some(index);
                        let row = ui
                            .push_id(index, |ui| {
                                ui.selectable_label(picked, format!("{field}: {shown}"))
                            })
                            .inner;
                        if row.clicked() {
                            self.find.picked = Some(index);
                        }
                    }
                },
            );
        }
        self.find.hits = Some((hits, truncated));
    }

    /// The query the fields name, in the scope they name.
    fn find_query(&self) -> Result<Query, FindError> {
        let scope = scope_of(self.find.whole_document);
        match KINDS[self.find.kind.min(KINDS.len() - 1)] {
            Kind::Text => Query::text(
                &self.find.query,
                TextOptions {
                    match_case: self.find.match_case,
                    whole_word: self.find.whole_word,
                    regex: self.find.regex,
                },
                scope,
            ),
            Kind::Font => Query::font(&self.find.query, scope),
            Kind::Color => {
                let color =
                    Rgba8::from_hex(self.find.query.trim()).ok_or(FindError::NothingMatches)?;
                Ok(Query::color(color, scope))
            }
            Kind::Symbol => {
                let symbol = symbol_named(self.document(), &self.find.query)
                    .ok_or(FindError::NothingMatches)?;
                Ok(Query::symbol(symbol, scope))
            }
        }
    }

    pub(in crate::workspace) fn find_search(&mut self) {
        self.find.picked = None;
        match self.find_query() {
            Ok(query) => {
                let found = find::search(self.document(), 0, &query);
                self.find.hits = Some((found.hits, found.truncated));
            }
            Err(error) => {
                let text = self.refusal_text(&error);
                self.report(text);
            }
        }
    }

    /// Replaces the match the user picked, or every match when `all`, as one undo step once the
    /// text worker has laid the new text out.
    pub(in crate::workspace) fn find_replace(&mut self, all: bool) {
        let which = if all {
            ReplaceWhich::All
        } else {
            let Some((hits, _)) = &self.find.hits else {
                self.report(tr!(self, "find-err-no-hit"));
                return;
            };
            let Some(hit) = self.find.picked.and_then(|index| hits.get(index)) else {
                self.report(tr!(self, "find-err-no-hit"));
                return;
            };
            ReplaceWhich::Only(hit.target())
        };
        let query = match self.find_query() {
            Ok(query) => query,
            Err(error) => {
                let text = self.refusal_text(&error);
                self.report(text);
                return;
            }
        };
        let with = match self.find_with() {
            Ok(with) => with,
            Err(text) => {
                self.report(text);
                return;
            }
        };
        let id = self.background.next_id();
        self.find.pending = Some(id);
        self.background.submit_text(TextJob::FindReplace {
            id,
            document: self.active().snapshot(),
            scene: 0,
            query,
            with,
            which,
        });
    }

    /// What the replacement field names, for the kind being searched.
    fn find_with(&self) -> Result<With, String> {
        let text = self.find.with.as_str();
        let refused = |error: FindError| self.refusal_text(&error);
        match KINDS[self.find.kind.min(KINDS.len() - 1)] {
            Kind::Text => With::text(text).map_err(refused),
            Kind::Font => With::font(text).map_err(refused),
            Kind::Color => Rgba8::from_hex(text.trim())
                .map(With::color)
                .ok_or_else(|| tr!(self, "find-err-color", &[("text", text)])),
            Kind::Symbol => symbol_named(self.document(), text)
                .map(With::symbol)
                .ok_or_else(|| tr!(self, "find-err-nothing")),
        }
    }

    /// The replacement the text worker made: its commands are applied as one undo step, if the
    /// document is still the one they were made for.
    pub(in crate::workspace) fn find_replaced(
        &mut self,
        id: u64,
        document: Arc<Document>,
        result: Result<Replacement, String>,
    ) {
        if self.find.pending.take_if(|p| *p == id).is_none() {
            return;
        }
        self.status = None;
        if !Arc::ptr_eq(&document, &self.active().snapshot()) {
            self.report(tr!(self, "find-changed"));
            return;
        }
        match result {
            Err(reason) => self.report(tr!(self, "find-failed", &[("reason", &reason)])),
            Ok(made) if made.commands.is_empty() => self.report(tr!(self, "find-nothing")),
            Ok(made) => {
                let replaced = made.report.replaced.to_string();
                let skipped = made.report.skipped.to_string();
                self.run_batch(made.commands, "replace");
                self.find.hits = None;
                self.find.picked = None;
                let text = format!(
                    "{} {}",
                    tr!(self, "find-replaced-count", &[("count", &replaced)]),
                    tr!(self, "find-skipped", &[("count", &skipped)])
                );
                self.report(text);
            }
        }
    }
}
