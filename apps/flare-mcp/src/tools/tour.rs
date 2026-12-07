//! The interactive tours as data: what each tour lights and says, in a language of the interface.
//! A tour is drawn over the stage by the desktop and browser; here an agent can read it.

use flare_i18n::{Language, Translator};
use rmcp::{handler::server::wrapper::Parameters, tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::server::{FlareServer, Outcome};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListTours {
    /// Only this tour: welcome, draw, frames, symbols, animate, rig, effects or publish.
    pub id: Option<String>,
    /// The language of the words, as a tag such as `de` or `pt-BR`. Default `en`.
    pub language: Option<String>,
}

#[tool_router(router = tour_tools, vis = "pub(super)")]
impl FlareServer {
    #[tool(
        description = "The interactive tours: each tour's steps with the id of the widget it lights, its words in the language asked and what finishes it (`next`, or the action that does)."
    )]
    fn list_tours(&self, Parameters(a): Parameters<ListTours>) -> Outcome {
        let code = a.language.as_deref().unwrap_or("en");
        let language = Language::from_code(code)
            .ok_or_else(|| format!("{code:?} is not a language of the interface"))?;
        let tours = flare_tour::describe(&Translator::new(language), a.id.as_deref());
        if tours.as_array().is_some_and(Vec::is_empty) {
            return Err(format!("no tour is called {:?}", a.id.unwrap_or_default()));
        }
        Ok(tours.to_string())
    }
}
