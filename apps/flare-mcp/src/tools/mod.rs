//! The tools an agent can call, grouped by what they touch. Each is a thin layer over the same
//! edit commands, frame operations and renderer that the CLI and desktop app use.

mod bend_edge;
mod bones;
mod brushes;
mod color_effect;
mod combine;
mod deform;
mod draw;
mod effects;
mod envelope;
mod erase;
mod export;
mod fill;
mod find;
mod frames;
mod freeze;
mod game;
mod grow;
mod hints;
mod history;
mod import_into;
mod layer_kind;
mod layer_link;
mod layer_ops;
mod magnet;
mod mannequin;
mod mannequin_models;
mod media;
mod move_corner;
mod multi_frame;
mod outline;
mod pixels;
mod polygon;
mod primitive;
mod read;
mod rigs;
mod scripts;
mod shaders;
mod shapes;
mod shortcuts;
mod smooth;
mod sound;
mod stop_motion;
mod stopmotion;
#[cfg(test)]
mod stopmotion_tests;
mod strokes;
mod symbols;
mod text;
mod timeline;
mod tour;
mod tween;
mod vector_erase;
mod video;
mod warp;
mod width;

use rmcp::handler::server::router::tool::ToolRouter;

use crate::server::FlareServer;

impl FlareServer {
    /// Every tool, from the groups' routers.
    pub(crate) fn router() -> ToolRouter<Self> {
        Self::read_tools()
            + Self::export_tools()
            + Self::draw_tools()
            + Self::polygon_tools()
            + Self::shape_tools()
            + Self::stroke_tools()
            + Self::frame_tools()
            + Self::text_tools()
            + Self::find_tools()
            + Self::timeline_tools()
            + Self::layer_op_tools()
            + Self::layer_kind_tools()
            + Self::effect_tools()
            + Self::multi_frame_tools()
            + Self::history_tools()
            + Self::bone_tools()
            + Self::brush_tools()
            + Self::stopmotion_tools()
            + Self::sound_tools()
            + Self::import_into_tools()
            + Self::tween_tools()
            + Self::shortcut_tools()
            + Self::shader_tools()
            + Self::symbol_tools()
            + Self::color_effect_tools()
            + Self::deform_tools()
            + Self::layer_link_tools()
            + Self::freeze_tools()
            + Self::fill_tools()
            + Self::game_tools()
            + Self::tour_tools()
            + Self::pixel_tools()
            + Self::bend_edge_tools()
            + Self::move_corner_tools()
            + Self::magnet_tools()
            + Self::vector_erase_tools()
            + Self::erase_tools()
            + Self::project_rig_tools()
            + Self::stop_motion_tools()
            + Self::mannequin_tools()
            + Self::mannequin_model_tools()
            + Self::video_tools()
            + Self::media_tools()
            + Self::script_tools()
            + Self::warp_tools()
            + Self::width_tools()
            + Self::primitive_tools()
            + Self::hint_tools()
            + Self::combine_tools()
            + Self::grow_tools()
            + Self::smooth_tools()
            + Self::envelope_tools()
            + Self::outline_tools()
    }
}
