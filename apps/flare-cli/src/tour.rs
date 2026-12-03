//! `flare tour`: the interactive tours as data. A tour lights widgets on the stage, which a
//! command line has none of, so this lists what each tour shows and says, in a language of the
//! interface; the behaviour is `flare_tour::describe`.

use anyhow::{Context, Result};
use clap::Args;
use flare_i18n::{Language, Translator};
use serde_json::Value;

#[derive(Args)]
pub struct TourArgs {
    /// Only this tour (welcome, draw, frames, symbols, animate, rig, effects or publish).
    pub id: Option<String>,
    /// The language of the words, as a tag such as `de` or `pt-BR`. Default `en`.
    #[arg(long, default_value = "en")]
    pub language: String,
}

pub fn run(args: TourArgs) -> Result<Value> {
    let language = Language::from_code(&args.language)
        .with_context(|| format!("{:?} is not a language of the interface", args.language))?;
    let tours = flare_tour::describe(&Translator::new(language), args.id.as_deref());
    if tours.as_array().is_some_and(Vec::is_empty) {
        anyhow::bail!("no tour is called {:?}", args.id.unwrap_or_default());
    }
    Ok(tours)
}
