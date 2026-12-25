//! What the workspace does for each tool: wiring pointer events and settings to what the tool
//! computes in `flare-tools`. The folders there and the files here go by the same names.

pub(super) mod anchors;
pub(super) mod art_brush;
pub(super) mod asset_warp;
pub(super) mod bend;
pub(super) mod bend_view;
pub(super) mod blend;
pub(super) mod bone;
pub(super) mod brush;
pub(super) mod camera;
pub(super) mod edge_bend;
pub(super) mod eraser;
pub(super) mod gradient_transform;
pub(super) mod hand;
pub(super) mod lasso;
pub(super) mod magic_wand;
pub(super) mod magnet;
pub(super) mod paint;
pub(super) mod paint_frames;
pub(super) mod paint_pointer;
pub(super) mod pen;
pub(super) mod pen_button;
pub(super) mod polygon;
pub(super) mod preview_mesh;
pub(super) mod primitive;
pub(super) mod primitive_view;
pub(super) mod raster_swatch;
pub(super) mod rotate_view;
pub(super) mod stage_pointer;
pub(super) mod steady_stroke;
pub(super) mod stroke_preview;
pub(super) mod text;
pub(super) mod text_fonts;
pub(super) mod text_preview;
pub(super) mod vector_eraser;
pub(super) mod warp;
pub(super) mod warp_handles;
pub(super) mod warp_view;
pub(super) mod width;
pub(super) mod width_saved;
pub(super) mod width_view;

/// The state of the tools that act on a drag and then let go: the Magnet's pull, and the tool
/// the pen's button gives back from the Eraser.
#[derive(Default)]
pub(in crate::workspace) struct Springs {
    pub(in crate::workspace) magnet: magnet::MagnetState,
    pub(in crate::workspace) asset_warp: asset_warp::WarpState,
    pub(in crate::workspace) width: width::WidthState,
    pub(in crate::workspace) gradient_transform: gradient_transform::GradientState,
    pub(in crate::workspace) edge_bend: edge_bend::EdgeBendState,
    pub(in crate::workspace) warp: warp::WarpState,
    pub(in crate::workspace) bend: bend::BendState,
    pub(in crate::workspace) primitive: primitive::PrimitiveState,
    pub(in crate::workspace) pen_button: Option<super::Tool>,
    pub(in crate::workspace) hints: super::shape_hints::HintState,
}
