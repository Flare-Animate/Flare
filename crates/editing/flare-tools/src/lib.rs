//! What the drawing and selection tools compute, with no window in sight. Each tool has a folder
//! of its own with its code and its tests: the Pen and its path building, the Pencil's smoothing,
//! the Brush and its nib, the Free Transform handles, the Selection and Lasso picking, the
//! Subselection, Add, Delete and Convert Anchor Point edits, the Ruler and the Mirror, the Magic
//! Wand's picking and clearing of bitmap pixels, Blur and Smudge on those pixels, and the operations of the Paint Bucket and Ink Bottle, the Eraser, Text, grouping, the clipboard,
//! alignment, the square and circle Shift draws with the Rectangle and Oval, tweens and Graphic playback, lip sync (a mouth Graphic keyed to a sound), placing the reference mannequin, and a video brought in
//! to draw over. What several of them share is in `common`.
//!
//! Everything here is a pure function of a document and numbers, so it is tested without a UI.
//! [`ops`] gathers the operations that turn a gesture into commands under one name.
#![forbid(unsafe_code)]

pub mod add_anchor;
pub mod arrange;
pub mod art_brush;
pub mod blend;
pub mod bones;
pub mod brush;
pub mod clipboard;
pub mod color_effect;
pub mod combine;
mod common;
pub mod convert_anchor;
pub mod deformer;
pub mod delete_anchor;
pub mod drawing;
pub mod effects;
#[cfg(test)]
mod elements_tests;
pub mod envelope;
pub mod eraser;
pub mod free_transform;
pub mod freeze;
pub mod game;
pub mod gradient_transform;
pub mod grouping;
pub mod grow;
pub mod guide;
pub mod hints;
pub mod lasso;
pub mod layer_link;
pub mod library;
pub mod line;
pub mod lipsync;
pub mod magic_wand;
pub mod magnet;
pub mod mannequin;
pub mod mirror;
pub mod multi_frame;
pub mod not_yet;
pub mod ops;
pub mod paint;
pub mod paint_brush;
pub mod pen;
pub mod pencil;
pub mod pivot;
pub mod playback;
pub mod polygon;
pub mod primitive;
pub mod reshape;
pub mod ruler;
pub mod selection;
pub mod shape_tools;
pub mod smooth;
pub mod snap_align;
pub mod square;
pub mod stacking;
pub mod stick_figure;
pub mod stroke_mode;
pub mod subselection;
#[cfg(test)]
mod test_support;
pub mod text;
pub mod to_bitmap;
pub mod trace;
pub mod tween;
pub mod video;
pub mod warp;
pub mod width;
