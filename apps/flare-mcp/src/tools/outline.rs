//! The movie as an outline for an agent: its scenes, layers and keyframes with what each holds,
//! and the library's symbols with their uses. The same tree `flare info --tree` and the desktop
//! Movie Explorer show (`flare_editor::explorer`).

use rmcp::{tool, tool_router};

use crate::server::{FlareServer, Outcome};

#[tool_router(router = outline_tools, vis = "pub(super)")]
impl FlareServer {
    #[tool(
        description = "The movie as an outline, read-only: each scene with its layers, each layer with its keyframes (start, duration) and what each holds (shape, instance with its symbol, bitmap, camera, armature), and the library's symbols with their kind and how many instances use each."
    )]
    fn movie_outline(&self) -> Outcome {
        self.read(|state| {
            Ok(flare_editor::explorer::outline_json(
                state.session.document(),
            ))
        })
    }
}
