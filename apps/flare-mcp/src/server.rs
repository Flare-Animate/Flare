//! The server: the open project, what the agent may do to it, and the rmcp handler.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

use flare_history::EditorSession;
use rmcp::{
    ServerHandler,
    handler::server::router::tool::ToolRouter,
    model::{ServerCapabilities, ServerConfig},
    tool_handler,
};
use serde_json::Value;

/// What the connected agent may do.
#[derive(Debug, Clone, Default)]
pub struct Permissions {
    /// Allow tools that change the document or save it.
    pub write: bool,
    /// Directory exports may be written into. Exports are disabled when `None`.
    pub export_dir: Option<PathBuf>,
}

pub(crate) struct State {
    pub session: EditorSession,
    /// The settings file the saved width profiles are read from and written to; the person's own
    /// when `None`. A test names one of its own.
    pub settings_file: Option<PathBuf>,
    pub path: PathBuf,
    /// The file at `path` was written by this server (save_as), so saving may replace it whatever
    /// the project was opened from.
    pub owned: bool,
    pub permissions: Permissions,
    /// Fonts the operator gave, known by name to text next to the system's.
    pub fonts: flare_runtime::ExtraFonts,
    /// How Google Fonts families text names are downloaded; `None` when the operator turned
    /// that off, and text then falls back to the next family in its list.
    pub google_fonts: Option<flare_webfonts::Downloader>,
    /// The ffmpeg and ffprobe videos are read with, when not those on PATH.
    pub video_tools: Option<flare_ffmpeg::Tools>,
    /// The frame `goto_frame` last went to; where `draw_rect` draws when it is not told a frame.
    /// It is where a person is looking, not part of the project, so it is not saved or undone.
    pub playhead: u32,
    /// The Rhubarb Lip Sync program lip sync runs: `None` finds the installed one, `Some(None)`
    /// means there is none.
    pub rhubarb: Option<Option<PathBuf>>,
}

/// The open project behind a handle that rmcp can clone into each request.
#[derive(Clone)]
pub struct FlareServer {
    pub(crate) state: Arc<Mutex<State>>,
    pub(crate) tool_router: ToolRouter<Self>,
}

/// A tool's answer: JSON text on success, a message the agent can read on failure (rmcp marks
/// the failure as an error result).
pub(crate) type Outcome = Result<String, String>;

impl FlareServer {
    /// Opens a project: a `.flare`, or an Animate `.fla`, `.xfl` or XFL folder. The save tool
    /// writes it back to the same file in the same format.
    pub fn open(path: PathBuf, permissions: Permissions) -> Result<Self, flare_runtime::LoadError> {
        let loaded = flare_runtime::load(&path)?;
        let (document, path) = (loaded.document, loaded.path);
        Ok(Self {
            state: Arc::new(Mutex::new(State {
                session: EditorSession::new(document),
                settings_file: None,
                path,
                owned: false,
                permissions,
                fonts: flare_runtime::ExtraFonts::default(),
                google_fonts: Some(flare_webfonts::Downloader::for_programs()),
                video_tools: None,
                playhead: 0,
                rhubarb: None,
            })),
            tool_router: Self::router(),
        })
    }

    /// Keeps the saved width profiles in `file` instead of the person's own settings file.
    #[must_use]
    pub fn with_settings_file(self, file: PathBuf) -> Self {
        self.lock().settings_file = Some(file);
        self
    }

    /// Makes the fonts in `fonts` (the bytes of font files) known to text by their family names.
    #[must_use]
    pub fn with_fonts(self, fonts: Vec<Vec<u8>>) -> Self {
        self.lock().fonts = std::sync::Arc::new(fonts);
        self
    }

    /// Downloads Google Fonts families with `downloader`, or never with `None`.
    #[must_use]
    pub fn with_google_fonts(self, downloader: Option<flare_webfonts::Downloader>) -> Self {
        self.lock().google_fonts = downloader;
        self
    }

    /// Reads videos with these programs rather than the ffmpeg and ffprobe on PATH. Tests use
    /// this so they do not depend on what a machine has installed.
    #[must_use]
    pub fn with_video_tools(self, tools: flare_ffmpeg::Tools) -> Self {
        self.lock().video_tools = Some(tools);
        self
    }

    /// Runs `rhubarb` for lip sync rather than the installed Rhubarb Lip Sync, or none with
    /// `None`. Tests use this so they do not depend on what a machine has installed.
    #[must_use]
    pub fn with_rhubarb(self, rhubarb: Option<PathBuf>) -> Self {
        self.lock().rhubarb = Some(rhubarb);
        self
    }

    pub(crate) fn lock(&self) -> MutexGuard<'_, State> {
        // A panic while the project was locked cannot leave it half-edited (edits are applied
        // whole or not at all), so the data is still sound.
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Runs a tool that only looks at the project.
    pub(crate) fn read(&self, f: impl FnOnce(&State) -> Result<Value, String>) -> Outcome {
        f(&self.lock()).map(|value| value.to_string())
    }

    /// Runs a tool that changes the project, after the permission and revision checks.
    pub(crate) fn write(
        &self,
        expected_revision: Option<u64>,
        f: impl FnOnce(&mut State) -> Result<Value, String>,
    ) -> Outcome {
        let mut state = self.lock();
        if !state.permissions.write {
            return Err(
                "this server is read-only; restart it with write access to change the project"
                    .to_owned(),
            );
        }
        if let Some(expected) = expected_revision {
            let current = state.session.revision();
            if expected != current {
                return Err(format!(
                    "revision mismatch: expected {expected} but the project is at {current}; call get_info and re-read before editing"
                ));
            }
        }
        f(&mut state).map(|value| value.to_string())
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for FlareServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build()).with_instructions(
            "Edit the open Flare project. Read tools are always available; changes need write \
             access and are only saved by the save tool. Pass expected_revision (from get_info) \
             to avoid overwriting newer changes.",
        )
    }
}
