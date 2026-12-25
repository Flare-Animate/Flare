//! Shared test helpers; the tests themselves are in the modules below.
#![allow(clippy::expect_used)]

use super::*;
use egui::{Color32, Event, Key, Modifiers, Pos2, RawInput, Rect, Vec2};
use flare_commands::Command;
use flare_core::{DocumentId, FrameRate, LayerId, Rgba8, SceneId, ShapeId, SymbolId};
use flare_dock::{self, Pane};
use flare_document::{Content, Document, FrameSpan, Layer, Scene, Shape, Timeline, Tween};
use flare_editor::timeline_view;
use flare_menubar::{MENU_LAYOUT, MenuAction, MenuEntry};
use flare_runtime::Mode;
use flare_tools::free_transform::handles::{self, Handle};
use flare_tools::ops::{self, SpanRef};
use glamx::{DAffine2, DVec2};
use std::num::NonZeroU32;
use std::path::PathBuf;

mod fixtures;
use fixtures::*;
mod rotate_view;
mod sound_helpers;
use sound_helpers::{drain_audio, wav_file};
mod waiting;
use waiting::wait_until;
mod anchor_tools;
mod art_brush;
mod asset_warp;
mod basics;
mod bend_tool;
mod bitmap_store;
mod blend;
mod bone;
mod brush_import;
mod brush_mode;
mod brush_nib;
mod brush_stroke;
mod brush_textures;
mod camera;
mod chord_dispatch;
mod clip_library;
mod close_prompt;
mod collapse;
mod color_section;
mod combine_objects;
mod command_palette;
mod discord_presence;
mod drawing_alone;
mod drawing_into_layers;
mod ease_window;
mod edge_bend;
mod effects;
mod eraser;
mod fill_apply;
mod find_replace_panel;
mod frame_focus;
mod frame_menu;
mod frame_picker;
mod frame_rate;
mod frames_text_and_sound;
mod free_drag;
mod game_editor;
mod game_panel;
mod gradient_transform;
mod graphic_playback;
mod grow_shapes;
mod hand_pan;
mod held_move;
mod home;
mod home_extra;
mod home_recent;
mod import_into;
mod in_place;
mod instance_color;
mod interface_size;
mod keyframe_marks;
mod language;
mod lasso_fill;
mod layer_depth;
mod layer_drag;
mod layer_header;
mod layer_names;
mod layer_ops;
mod layer_parent;
mod layer_transparency;
mod layers_and_symbols;
mod learn;
mod line_shift;
mod lip_sync;
mod live_transform;
mod loop_range;
mod magic_wand;
mod magnet;
mod mannequin;
mod mannequin_reference;
mod media_library;
mod media_sound;
mod menus_and_recovery;
mod menus_like_animate;
mod motion_editor;
mod motion_tween_drop;
mod movie_explorer;
mod movie_scripts;
mod multiple_frames;
mod narrow_bars;
mod narrow_window;
mod native_pen;
mod new_document_dialog;
mod nothing_left_in_english;
mod number_fields;
mod object_drawing;
mod onion_settings;
mod open_any;
mod options_fit;
mod paint_areas;
mod paint_brush;
mod paint_frames;
mod paint_gap_size;
mod paint_tools;
mod panel_fold;
mod panel_scrolling;
mod panels_and_view;
mod panels_float;
mod paste_into_layer;
mod pasteboard;
mod pen_and_selection;
mod pen_button;
mod pencil_pressure;
mod phone_layout;
mod phone_window;
mod polygon_lasso;
mod polygon_tool;
mod preferences_dialog;
mod primitive_tools;
mod properties_context;
mod properties_tabs;
mod publish_popup;
mod publish_settings;
mod quit;
mod rail;
mod raster_layers;
mod release_frame;
mod rendering_and_workers;
mod rigs_panel;
mod rulers_and_mirror;
mod save_flare;
mod save_formats;
mod scene_name;
mod selected_frames_edited;
mod selection_follows_playhead;
mod shader_editor;
mod shaders_panel;
mod shape_hints;
mod shape_shift;
mod shortcut_editor;
mod snap_align;
mod sound_scrub;
mod space_hand;
mod span_drop;
mod spans_and_handles;
mod splash;
mod stage_menu;
mod stage_pointer;
mod stage_rulers;
mod stage_zoom;
mod status_bar;
mod steady_stroke;
mod stop_motion_panel;
mod stroke_style;
mod studio_feedback;
mod studio_feedback_12;
mod studio_feedback_13;
mod studio_feedback_2;
mod studio_feedback_3;
mod studio_feedback_3b;
mod studio_feedback_5;
mod studio_feedback_6;
mod studio_feedback_7;
mod studio_feedback_8;
mod studio_feedback_9;
mod swatches;
mod symbol_dialog;
mod tab_strip;
mod text_fonts;
mod text_helpers;
mod text_keys;
mod text_objects;
mod timeline_animating;
mod timeline_clicks;
mod timeline_endless;
mod timeline_frame_buttons;
mod timeline_frames;
mod timeline_names_column;
mod timeline_scrub;
mod tool_pins;
mod tool_slots;
mod tool_strip;
mod tool_tab_stroke;
mod tools_and_menus;
mod tools_translated;
mod tour;
mod transform_pointer;
mod translated_chrome;
mod translated_menu_bar;
mod translated_side_panels;
mod translated_start_messages;
mod transport;
mod tween_inspector;
mod tweens;
mod undo_pictures;
mod vector_eraser;
mod video_import;
mod warp;
mod width_tool;
mod window_controls;
mod window_menu;
mod workspaces;
use text_helpers::{drawn_shape, text_workspace, type_text};

fn document() -> Document {
    // A blank 24-frame keyframe, so a drawing joins a span of the length the old drawing default
    // gave and the frame tests keep their room.
    let blank = FrameSpan::new(0, NonZeroU32::new(24).expect("24"), Content::Empty);
    let layer = Layer::new(LayerId::new(), "Layer 1", vec![blank]).expect("layer");
    let scene = Scene::new(SceneId::new(), "Scene 1", Timeline::new(vec![layer]));
    let rate = FrameRate::new(24, 1).expect("rate");
    Document::new(DocumentId::new(), rate, vec![scene], vec![]).expect("document")
}

/// A new document with nothing in it: no keyframe at all, as the blank and dirty checks need.
fn blank_workspace() -> Workspace {
    let layer = Layer::new(LayerId::new(), "Layer 1", vec![]).expect("layer");
    let scene = Scene::new(SceneId::new(), "Scene 1", Timeline::new(vec![layer]));
    let rate = FrameRate::new(24, 1).expect("rate");
    let document = Document::new(DocumentId::new(), rate, vec![scene], vec![]).expect("document");
    Workspace::new(document, None)
}

/// A workspace drawn at the interface's design size, so a test's points are its window's: a
/// zoom taking hold between two passes would lay the window out again under the clicks.
fn workspace() -> Workspace {
    let mut ws = Workspace::new(document(), None);
    ws.interface_size = 1.0;
    ws
}

fn layer_count(ws: &Workspace) -> usize {
    ws.document().scenes()[0].timeline().layers().len()
}

fn input(time: f64, events: Vec<Event>) -> RawInput {
    RawInput {
        time: Some(time),
        // As tall as a common laptop screen at 2x, so Properties shows its longer sections whole.
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 900.0))),
        events,
        ..RawInput::default()
    }
}

/// Runs one UI pass. A real renderer consumes the texture updates; tests discard them.
fn pass(ws: &mut Workspace, ctx: &egui::Context, input: RawInput) {
    let mut output = ctx.run_ui(input, |ui| ws.show(ui));
    output.textures_delta.clear();
}

fn run(ws: &mut Workspace, ctx: &egui::Context, time: f64) {
    pass(ws, ctx, input(time, vec![]));
}

fn key(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers,
    }
}

fn rect(ws: &mut Workspace) {
    ws.commit_rectangle(Pos2::new(10.0, 10.0), Pos2::new(110.0, 60.0));
}

/// The elements the first layer's keyframe at frame 0 holds, bottom first. Shapes drawn one after
/// another land there, so "the nth drawing" is the element `n - 1` (index 0 of the old tests'
/// layers was the empty first layer).
fn drawings(ws: &Workspace) -> Vec<Content> {
    ws.document().scenes()[0].timeline().layers()[0]
        .span_at(0)
        .map(|s| s.elements().cloned().collect())
        .unwrap_or_default()
}

/// How many things are drawn in the document, over every layer and keyframe.
fn drawing_count(ws: &Workspace) -> usize {
    ws.document().scenes()[0]
        .timeline()
        .layers()
        .iter()
        .flat_map(|l| l.spans())
        .flat_map(|s| s.elements())
        .filter(|c| !matches!(c, Content::Empty))
        .count()
}

/// 1 when the `nth` drawing (counting from 1) is still on the first layer, else 0.
fn spans_of(ws: &Workspace, nth: usize) -> usize {
    usize::from(
        drawings(ws)
            .get(nth - 1)
            .is_some_and(|c| !matches!(c, Content::Empty)),
    )
}

/// The reference to the `nth` drawing (counting from 1) of the first layer's keyframe.
fn drawing_ref(ws: &Workspace, nth: usize) -> SpanRef {
    SpanRef {
        layer: ws.document().scenes()[0].timeline().layers()[0].id(),
        start: 0,
        element: nth - 1,
    }
}

/// Select the rectangle drawn by `rect()` (it covers 10..110 x 10..60).
fn draw_and_select(ws: &mut Workspace) {
    rect(ws);
    ws.set_tool(Tool::Select);
    ws.begin_drag(Pos2::new(50.0, 30.0));
    ws.end_drag(); // a plain press and release: selects, moves nothing
}

fn shape_bounds(ws: &Workspace) -> Rect {
    let scene = ws.scene_id().expect("scene");
    let selected = ws.selected.expect("selected");
    ops::span_bounds(ws.document(), scene, selected).expect("bounds")
}

fn active_spans(ws: &Workspace) -> Vec<(u32, u32)> {
    ws.active_layer()
        .expect("layer")
        .spans()
        .iter()
        .map(|s| (s.start(), s.duration().get()))
        .collect()
}

fn active_layer(ws: &Workspace) -> Layer {
    ws.active_layer().expect("layer").clone()
}

/// A workspace with symbol "Symbol 1" (a converted rectangle) placed in the scene, with
/// the instance selected.
fn with_symbol() -> (Workspace, SymbolId) {
    let mut ws = workspace();
    draw_and_select(&mut ws);
    ws.convert_selection_to_symbol();
    let symbol = ws.library.selected.expect("symbol");
    (ws, symbol)
}

fn symbol_layers(ws: &Workspace, symbol: SymbolId) -> usize {
    ws.session
        .document()
        .symbol(symbol)
        .expect("symbol")
        .timeline()
        .layers()
        .len()
}

/// How many elements the symbol's first frame holds over all its layers.
fn symbol_elements(ws: &Workspace, symbol: SymbolId) -> usize {
    ws.session
        .document()
        .symbol(symbol)
        .expect("symbol")
        .timeline()
        .layers()
        .iter()
        .filter_map(|l| l.span_at(0))
        .map(|s| s.element_count())
        .sum()
}

fn pen_triangle(ws: &mut Workspace) {
    ws.set_tool(Tool::Pen);
    for at in [(10.0, 10.0), (110.0, 10.0), (110.0, 90.0)] {
        ws.pen_press(Pos2::new(at.0, at.1));
        ws.pen_release();
    }
}

fn layer_names(ws: &Workspace) -> Vec<String> {
    ws.document().scenes()[0]
        .timeline()
        .layers()
        .iter()
        .map(|l| l.name().to_string())
        .collect()
}
