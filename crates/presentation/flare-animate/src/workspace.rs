//! The workspace: the open document, the tool in hand and everything on screen.
//!
//! The type lives here; what it can do is split by topic into the modules below.

use egui::{Pos2, Rect};
use flare_commands::Command;
use flare_core::{DocumentId, FrameRate, LayerId, SceneId, SymbolId};
use flare_dock::{self, Pane};
use flare_document::{Document, Layer, Scene, Timeline};
use flare_history::EditorSession;
use flare_runtime::{Mode, Runtime};
use flare_tools::ops::{self, SpanRef};
use flare_tools::pen::PenPath;
use flare_ui::view::StageView;
use std::path::PathBuf;

use flare_input::{InputSample, PenFeed};

mod arrange;
mod arrival;
mod assist;
mod background_work;
mod bitmap_store;
mod brush_import;
mod chords;
mod clip_library;
mod close_prompt;
mod combine_objects;
mod command_labels;
mod command_palette;
mod commands;
mod construct;
mod core;
mod dock;
mod drag_preview;
mod draw;
mod effects;
mod files;
mod fill_stops;
mod frame_focus;
mod frame_ranges;
mod furniture;
mod gestures;
mod gestures_freehand;
mod gradient_ramp;
mod graphic_playback;
mod groups;
mod grow_shapes;
mod guides;
mod help;
mod helpers;
mod import_into;
mod in_place;
mod instance_color;
mod instance_sound;
mod keyframe_marks;
mod menu_enabled;
mod movie_explorer;
mod rig_overlay;
mod shape_hints;
mod shape_hints_view;
mod snap_align;
pub use import_into::{IMPORT_INTO_EXTENSIONS, MAX_IMPORT_INTO_BYTES};
pub use media_import::{MediaKind, media_kind};
mod fault;
mod find_panel;
mod floating_panels;
mod freeze;
mod graphic_frames;
mod home;
mod home_custom;
mod home_list;
mod home_widgets;
mod language;
mod layer_header;
mod layer_kind;
mod layer_names;
mod layer_parent;
mod layer_pick;
mod layers;
mod learn;
mod library_folders;
mod lip_sync;
mod mannequin;
mod mannequin_model;
mod mannequin_reference;
mod media_import;
mod merged_select;
mod motion_tween;
mod open_any;
mod outlines;
mod paint_follow;
mod palette;
mod panel_fold;
mod panels;
mod parent_map;
mod pen_overlay;
mod phone;
mod pivot;
mod place;
mod playback;
mod preferences;
mod presence;
mod props_types;
mod publish_settings;
mod publish_window;
mod rail;
mod remove_transform;
mod render;
mod scene_name;
mod selection;
mod selection_check;
mod selection_look;
mod shell;
mod shortcut_editor;
mod sound;
mod sound_editor;
mod splash;
mod stage;
mod stage_furniture;
mod stage_menu;
mod stage_navigate;
mod stick_figure;
mod symbol_dialog;
mod symbols;
mod tabs;
mod to_bitmap;
mod tools;
mod touch;
mod tour;
mod transform_cursor;
mod transform_frame;
mod window_controls;
mod workspaces;
use tools::{anchors, stroke_preview, text_preview};
mod movie_scripts;
mod movie_scripts_window;
mod new_document;
mod new_document_presets;
#[cfg(test)]
mod tests;
mod timeline;
mod timeline_box;
mod timeline_cells;
mod timeline_free_drag;
mod timeline_labels;
mod timeline_layer_drag;
mod timeline_media;
mod timeline_names_edge;
mod timeline_rows;
mod timeline_sound;
mod tool_kind;
mod top_bar;
mod top_bar_classic;
mod types;
mod video_dialog;
mod video_import;

use dock::*;
use helpers::*;
use types::*;
pub(crate) const ANCHOR_INK: egui::Color32 = egui::Color32::from_rgb(40, 120, 255);
pub use flare_audio::AudioEvent;
pub use flare_tools::brush::BrushPreset;
pub use furniture::MIN_WINDOW_SIZE;
pub use panels::stop_motion::{Pictures, decode_stop_motion_pictures};
pub use preferences::{MAX_PREFERENCES_BYTES, Preferences};
pub use presence::PresenceSupport;
pub use publish_settings::PublishSettings;
pub use types::{
    DialogRequest, FrameOp, MAX_ONION_FRAMES, OnionSkin, Tool, WindowRequest, onion_ghosts,
};

pub struct Workspace {
    session: EditorSession,
    /// Symbols being edited in place, outermost first. Empty means editing the scene.
    contexts: Vec<Context>,
    /// Bumped whenever the editing context changes, so cached renders never mix contexts.
    context_serial: u64,
    path: Option<PathBuf>,
    frame: u32,
    playing: bool,
    /// Fractional frames accumulated while playing.
    play_remainder: f64,
    last_time: Option<f64>,
    texture: Option<StageTexture>,
    /// Recently shown frames, least recently used first.
    frame_cache: Vec<CachedFrame>,
    /// Drawing and file work that runs off the UI thread.
    background: Runtime,
    /// The frame being drawn, if any. A result for anything else is out of date and dropped.
    pending_render: Option<PendingRender>,
    /// Finished drawings waiting for the UI to turn them into textures.
    render_inbox: Vec<(u64, Result<egui::ColorImage, String>)>,
    /// The open or recover request in flight, if any.
    opening: Option<u64>,
    /// The other documents of the window, whole, in tab order without the current one.
    parked: Vec<Workspace>,
    /// This document's place among the tabs.
    position: usize,
    publish: PublishSettings,
    /// The Home page's state: the recent projects and how they are listed.
    home: home::HomeState,
    /// The interactive tour being walked, if any, and where the widgets it points at were drawn.
    tour: Option<flare_tour::TourRun>,
    tour_targets: flare_tour::Targets,
    /// Folders shown shut in the timeline, hiding the layers inside.
    collapsed_folders: std::collections::HashSet<LayerId>,
    /// The library panel's state.
    library: symbols::LibraryState,
    shaders: panels::shaders::ShaderPanel,
    game: panels::game::GamePanel,
    rigs: panels::rigs::RigPanel,
    stop_motion: panels::stop_motion::StopMotionPanel,
    /// The import being read, if any.
    importing: Option<u64>,
    /// The file being read to bring into this document, and whether it goes on the stage.
    importing_into: Option<(u64, bool)>,
    reverting: Option<u64>,
    revert_pending: bool,
    /// How many frames have been rendered (as opposed to taken from the cache).
    frames_rendered: u64,
    drag: Option<Drag>,
    /// What the stage is drawn from while a move or transform drag is held.
    drag_preview: drag_preview::DragPreviews,
    /// The Motion Editor panel's state.
    motion: panels::MotionEditor,
    /// The Edit Ease window of a classic tween.
    ease_editor: panels::EaseEditor,
    /// The map of which layer follows which.
    parent_map: parent_map::ParentMap,
    anchor_drag: Option<anchors::AnchorDrag>,
    /// A bone being drawn, or an armature being posed.
    bone_drag: Option<tools::bone::BoneDrag>,
    /// The joint the Bone or Selection tool last touched, which Properties edits.
    bone_joint: Option<flare_tools::bones::JointRef>,
    /// The point of a shape the Subselection tool has chosen, with the revision of the document it
    /// was chosen in: Delete takes it out, unless the document has changed since.
    selected_anchor: Option<(SpanRef, usize, u64)>,
    /// Set by Escape so the release that follows a cancelled drag commits nothing.
    drag_cancelled: bool,
    tool: Tool,
    selected: Option<SpanRef>,
    /// Which color the color panel edits.
    color_target: ColorTarget,
    /// Align panel option (not wired up yet).
    align_to_stage: bool,
    /// Scale (percent), rotation and skew (degrees) typed into the Transform panel.
    transform_edit: TransformEdit,
    /// The hex field in the Color panel while it is being typed in.
    hex_buffer: Option<String>,
    /// Where the pointer is over the stage, in stage units.
    pointer_stage: Option<Pos2>,
    /// The stage shows what the scene's camera sees, and cannot be edited while it does.
    camera_preview: bool,
    /// The theme and icon loaders have been installed on the egui context.
    chrome_ready: bool,
    /// Corner radius of new rectangles, in stage units.
    rect_radius: f32,
    poly_sides: u32,
    poly_star: bool,
    poly_inner: f32,
    /// The loop being drawn with the lasso, in stage coordinates.
    lasso: Vec<Pos2>,
    /// Lasso Fill: a finished loop is filled with the fill colour instead of selecting what it holds.
    lasso_fill: bool,
    /// The Magic Wand's settings and the pixels it has picked.
    wand: tools::magic_wand::WandTool,
    /// The Convert to Bitmap job on the pixels worker, while it is out.
    to_bitmap: Option<u64>,
    bitmap_store: bitmap_store::BitmapStore,
    /// The layer conversion on the pixels worker, if one is under way.
    layer_converting: Option<u64>,
    /// The Freeze Effects for Export job on the pixels worker, while it is out.
    freezing: Option<u64>,
    /// The Rotation tool's drag, its dial and the Alt tap that opens it.
    rotate: tools::rotate_view::RotateView,
    springs: tools::Springs,
    /// The points of the pencil or brush stroke being drawn, in stage coordinates.
    freehand: Vec<InputSample>,
    /// How the stroke being drawn is steadied and guided, for the tools that are.
    steady_stroke: Option<tools::steady_stroke::SteadyStroke>,
    /// A pen's pressure from a native source, for windowing that passes the pen as a mouse.
    pen_feed: PenFeed,
    brush_size: f32,
    /// The Paint Brush's width, light touch and tapers, kept while the tool is in hand.
    paint_brush: flare_tools::paint_brush::PaintBrushOptions,
    /// How wide the Eraser rubs, in stage units, and whether it deletes whole shapes instead.
    eraser_size: f32,
    eraser_faucet: bool,
    /// Animate's Eraser Mode, and whether the tip is round or square.
    eraser_mode: flare_tools::eraser::EraseMode,
    eraser_tip: flare_tools::eraser::TipShape,
    /// Where the drag in progress started, which Erase Inside looks at.
    eraser_start: Option<glamx::DVec2>,
    /// Whether how hard a pen presses sets the Eraser's width, as on a raster layer.
    eraser_pressure: bool,
    /// Which eraser the Eraser is: the one that rubs out, or a vector eraser of a type.
    eraser_kind: tools::vector_eraser::EraserKind,
    /// How far the Eraser has rubbed out along the drag in progress, when it rubs as it goes.
    live_erase: Option<tools::eraser::LiveErase>,
    /// The tip the brush paints with, and the nibs kept under a name.
    brush_shelf: flare_tools::brush::BrushShelf,
    /// The width profiles the person saved (Width tool, Saved profiles); kept in the preferences.
    width_profiles: Vec<flare_tools::width::saved::SavedProfile>,
    /// How thin a brush stroke gets at the lightest touch, as a fraction of its size.
    brush_light: f32,
    /// How quickly brush width grows with pressure.
    brush_pressure_gamma: f32,
    /// Whether the Pencil follows a pen's pressure, and how fine its lightest touch is.
    pencil_pressure: flare_tools::pencil::PencilPressure,
    /// How far a smoothed line may stray from the drag, in screen pixels.
    smoothing: f32,
    /// The frames selected in the timeline (Shift-click), if any.
    frame_range: Option<FrameRange>,
    /// The other layers whose frames `frame_range` takes in, the same frames on each, when a box
    /// was dragged across several rows. Only read while `frame_range` is set.
    frame_range_more: Vec<LayerId>,
    /// What Copy Frames remembered, for Paste Frames. It goes along to another tab.
    frame_clipboard: Option<clip_library::FrameClips>,
    /// Whether Copy, Paste and Delete act on the timeline's frames or on the stage.
    frame_focus: frame_focus::FrameFocus,
    /// Whether the Space bar is held over the stage, which lends it the Hand until it is let go.
    space_hand: bool,
    /// What a symbol edited in place with a turn or mirror painted this pass, to be reshaped.
    content_paint: Option<in_place::ContentPaint>,
    /// The document state and playhead the selection was last checked against, so an unchanged
    /// one is not rechecked every frame.
    selection_checked: Option<selection_check::SelectionStamp>,
    /// Bounds of the selected spans, for the document state and selection they were made for.
    selection_rects_cache: std::cell::RefCell<Option<SelectionRects>>,
    /// The boxes and the dots the stage draws for the selection, for what they were made for.
    selection_look_cache: std::cell::RefCell<Option<selection_look::CachedLook>>,
    /// How close, in stage units, a press must be to a scale handle to grab it.
    handle_radius: f32,
    /// Shift is held: corner scaling keeps the proportions, rotation goes in steps, and a line
    /// keeps to the nearest 45 degrees.
    uniform_scale: bool,
    /// Alt is held: an edge handle skews instead of scaling.
    skew_modifier: bool,
    /// What Copy remembered, for Paste. It goes along to another tab.
    clipboard: Vec<ops::ClipItem>,
    /// Something was just copied or cut here: the system's clipboard is told so on the next pass,
    /// because on Windows Ctrl+V reaches the window only while it holds text.
    clip_to_system: bool,
    /// The document `clipboard` was copied from, whose library lends what it needs to the
    /// document it is pasted into.
    clip_library: Option<std::sync::Arc<flare_document::Document>>,
    /// Timeline zoom: 1.0 fits the whole scene in the panel.
    timeline_zoom: f32,
    /// Where the timeline's parts were drawn on the last pass, for pointing at a frame.
    timeline_layout: Option<timeline::Layout>,
    /// What a press on the timeline holds: a span, an onion-skin marker or a layer's row.
    timeline_grab: Option<timeline_layer_drag::Grab>,
    /// The next timeline draw sets the zoom at which the scene fills the panel (the Fit button).
    timeline_fit: bool,
    /// Spans selected along with `selected` (Shift-click). Move and Delete act on all of them.
    also_selected: Vec<SpanRef>,
    /// A drawing cut only to select part of it: the document's revision right after the cut and
    /// the pieces selected, so the cut is taken back if they are let go untouched.
    untouched_cut: Option<(u64, u64, Vec<SpanRef>)>,
    stage_view: StageView,
    /// The stage panel's last rectangle, so menu zoom can aim at its center.
    stage_panel: Rect,
    current_layer: Option<LayerId>,
    /// Layers picked along with the active one (Ctrl or Shift and a click on a name).
    layers_picked: Vec<LayerId>,
    /// The pivot moved for a selection that has none of its own (a drawing, several things).
    temp_pivot: Option<pivot::TempPivot>,
    /// The pivot being dragged, where it is now.
    pivot_drag: Option<Pos2>,
    /// The layer being renamed in the timeline and the text so far.
    layer_renaming: Option<(LayerId, String)>,
    layer_rename_serial: u32,
    /// The scene's name while it is being edited in the bar above the stage.
    scene_renaming: Option<String>,
    scene_rename_serial: u32,
    /// The layer a right click in the timeline's layer column opened a menu for.
    layer_menu_for: Option<LayerId>,
    /// Whether the menu a right click of a frame opens is the one for frames, not for a layer.
    frame_menu_open: bool,
    /// A native menu bar owns the menu and its shortcuts, so the in-window ones step aside.
    native_menu: bool,
    /// Quit was asked for and is under way: every document with unsaved work is asked about in
    /// turn, in the window, before the app may close. Cancel on any of them ends it.
    quit_requested: bool,
    /// Where the new-document button of the tab strip was drawn last.
    tab_plus: egui::Rect,
    /// The tab a close was asked for while it held unsaved work: the prompt is open for it.
    close_prompt: Option<usize>,
    /// The document on show is closed once the save asked for by the prompt has been written.
    close_after_save: bool,
    /// The save the prompt asked for is waiting on the Save As picker, which the shell shows.
    awaiting_save_as: bool,
    /// The panel arrangement, the panel open beside the strip, and changes asked for while drawn.
    panels: rail::Panels,
    onion: OnionSkin,
    test_movie_requested: bool,
    /// The pen tool's path while it is being drawn.
    pen: PenPath,
    /// Stage size being edited in the tools panel, applied when the edit finishes.
    stage_edit: Option<(u32, u32)>,
    fps_edit: Option<f64>,
    /// Loop playback: on, playback goes round the loop range (the whole scene without one).
    looping: timeline_labels::Looping,
    muted: bool,
    /// Everything `report` has said, oldest first, for the Output panel.
    log: Vec<String>,
    /// A context a command asked the Properties panel for (the document's settings), until the
    /// selection or the tool changes.
    props_forced: Option<(PropsContext, PropsKey)>,
    /// The paint of the selected shape being changed in the Properties panel.
    shape_paint_edit: Option<ShapePaintEdit>,
    /// Position and size typed into the Object tab: x, y, width, height.
    /// The first frame being typed or dragged in the Looping section, until it is let go.
    playback_first_edit: Option<u32>,
    /// The Frame Picker window of the selected Graphic, and its pictures.
    graphic_frames: graphic_frames::GraphicFrames,
    /// The sound editor window: the waveform of the sound under the playhead, cut by dragging.
    sound_editor: sound_editor::SoundEditor,
    /// The color effect being dragged or typed in the Color Effect section, until it is let go.
    color_effect_edit: Option<(SpanRef, flare_document::ColorEffect)>,
    /// The Lip Syncing section's settings and the reading in progress.
    lip_sync: lip_sync::LipSyncPanel,
    find: find_panel::FindPanel,
    explorer: movie_explorer::ExplorerPanel,
    object_edit: Option<[f32; 4]>,
    status: Option<String>,
    dialog: Option<DialogRequest>,
    window_request: Option<WindowRequest>,
    titlebar_inset: f32,
    /// The window has no title bar of the system's, so the top bar carries its buttons.
    window_controls: bool,
    /// The window is maximized, which the middle button shows.
    window_maximized: bool,
    top_bar_id: egui::Id,
    preferences_id: egui::Id,
    publish_id: egui::Id,
    /// What the person chose for the interface's language, and the system's own, as a locale tag.
    language_choice: flare_i18n::Choice,
    system_locale: String,
    translator: flare_i18n::Translator,
    /// The language the CJK font was last looked for, so it is not looked for every frame.
    cjk_font_for: Option<flare_i18n::Language>,
    /// The palette in use, and the one the egui styles were last set up for.
    theme_mode: flare_ui::theme::Mode,
    styled_for: Option<flare_ui::theme::Mode>,
    /// How large the interface is drawn (`flare_ui::scale`), as a factor of its design size.
    interface_size: f32,
    /// Whether Flare is shown in the person's Discord status, and whether this surface can.
    discord_presence: bool,
    presence_support: presence::PresenceSupport,
    /// Which tool of each tool-strip slot was last picked from its list, by the slot's first name.
    slot_choice: std::collections::HashMap<&'static str, usize>,
    /// The slot whose list of tools is open, by its first name.
    slot_open: Option<&'static str>,
    /// Tools from the "…" list put in the strip, and the one being dragged there now.
    pinned_tools: Vec<&'static str>,
    /// The keyboard shortcuts in force, and the editor's state.
    shortcuts: flare_menubar::ShortcutMap,
    shortcut_editor: shortcut_editor::ShortcutEditor,
    palette: command_palette::Palette,
    slot_drag: Option<&'static str>,
    /// The Text tool's settings and the text being typed.
    text: groups::TextTool,
    /// How new shapes are painted.
    paint: groups::Paint,
    /// What the stage view shows besides the artwork.
    display: groups::Display,
    /// Which small windows are open.
    windows: groups::OpenWindows,
    /// Autosave and crash recovery.
    recovery: groups::Recovery,
    /// Sounds being decoded, imported and played.
    audio: groups::AudioState,
    /// The interface is driven with fingers: bigger targets everywhere (see `touch.rs`).
    touch: bool,
    /// Whether the touch style has been applied, and for which choice.
    styled_touch: Option<bool>,
    /// The arrangement a phone-sized window put away, kept to be given back at a wider size (see
    /// `phone.rs`); `None` while the window is wide.
    phone_stash: Option<flare_dock::Layout>,
    /// The command palette's state.
    search_palette: palette::Palette,
    /// The reference mannequin and the panel's view of it.
    mannequin: mannequin::MannequinState,
    /// Pictures being read to bring into the Library.
    media_pending: Vec<media_import::PendingImage>,
    /// The Effects panel: the node chosen, the view, a setting held.
    effects: effects::EffectsState,
    /// A video being brought in: probed, asked about or read.
    video_import: video_import::VideoImport,
    /// The Movie Scripts window, while a movie is open in it.
    movie_scripts: Option<movie_scripts::MovieScripts>,
}
