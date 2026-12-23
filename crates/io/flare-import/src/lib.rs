//! Import of modern Flash documents: XFL directories and `.fla` files that are zip
//! archives of XFL. See [`xfl`] for exactly what is and is not imported.
#![forbid(unsafe_code)]

mod anicraft;
mod apng;
mod bitmap;
pub mod brushes;
mod edges;
mod file_kinds;
mod flash_bitmap;
mod flipaclip;
pub mod flipnote;
mod foreign;
pub mod harmony;
mod keep;
pub mod legacy;
mod moho_images;
mod psd;
mod sequence_files;
mod shader_graph;
mod source;
mod still;
mod svg;
mod swf;
mod toonz;
mod video;
mod video_reference;
mod webp;
mod wick;
mod xfl;
mod xml;

pub use bitmap::{MAX_IMAGE_FRAMES, import_bitmap, import_image_sequence};
pub use brushes::{
    BrushProfileError, PROFILE_EXTENSIONS, ProfileKind, ProfileSet, import_profile_bytes,
    profile_kind,
};
pub use file_kinds::{
    IMPORT_EXTENSIONS, PROJECT_EXTENSIONS, PathKind, XFL_DOCUMENT_FILE, classify, is_xfl_document,
};
pub use flipnote::{looks_like_kwz, looks_like_ppm};
pub use foreign::{foreign_kind, import_foreign_bytes, import_foreign_path};
pub use sequence_files::{SEQUENCE_EXTENSIONS, read_sequence_files, sequence_paths};
pub use shader_graph::{
    MAX_SHADER_GRAPH_FILE_BYTES, ShaderGraphImportError, export_shader_graph, import_shader_graph,
};
pub use source::{DirSource, ZipSource, import_bytes, import_fla_bytes, import_path};
pub use still::{MAX_STILL_BYTES, STILL_EXTENSIONS, Still, read_still};
pub use swf::{import_swf_bytes, looks_like_swf};
pub use video_reference::{
    VIDEO_EXTENSIONS, VideoImportError, import_video, import_video_with, probe_video,
    probe_video_with, read_soundtrack_with, read_video, read_video_with, video_file_name,
};
pub(crate) use wick::looks_like_wick;
pub use xfl::{Diagnostic, FileSource, ImportError, Imported, Severity, frame_rate, import_xfl};
