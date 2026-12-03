//! The tours as data, for the command line and the MCP server, which have no stage to light but
//! can say what each tour shows and in what words.

use flare_i18n::Translator;
use serde_json::{Value, json};

use crate::TOURS;

/// Every tour with its name and its steps (the widget id, the words in the translator's language
/// and what finishes the step), or just the tour called `only`.
#[must_use]
pub fn describe(translator: &Translator, only: Option<&str>) -> Value {
    Value::Array(
        TOURS
            .iter()
            .filter(|tour| only.is_none_or(|id| tour.id == id))
            .map(|tour| {
                let steps: Vec<Value> = tour
                    .steps
                    .iter()
                    .map(|step| {
                        json!({
                            "target": step.target,
                            "text": translator.text(step.text),
                            "done": match step.done {
                                crate::Completion::Manual => json!("next"),
                                crate::Completion::On(event) => json!(event),
                            },
                        })
                    })
                    .collect();
                json!({
                    "id": tour.id,
                    "title": translator.text(tour.title),
                    "steps": steps,
                })
            })
            .collect(),
    )
}
