//! The commands the line understands, and their arguments.

use clap::Subcommand;
use std::path::PathBuf;

use crate::project;
use crate::stopmotion;

#[derive(Subcommand)]
pub(crate) enum Command {
    /// Identify a possible container from at most 4096 bytes, without executing it.
    Inspect { path: PathBuf },
    /// Inspect a validated rational frame rate and one zero-based frame boundary.
    Rate(crate::rate::RateArgs),
    /// Stop-motion sessions, their captures and their views.
    #[command(flatten)]
    StopMotion(stopmotion::Commands),
    /// The stop-motion session a project keeps: start, add a PNG as the next frame, list, hold,
    /// remove, change the rate, lay the frames on a layer, end; each one undo step.
    StopMotionProject {
        #[command(subcommand)]
        op: crate::stopmotion_project::ProjectCommands,
    },
    /// Create an empty project with one scene and one layer.
    New {
        path: PathBuf,
        #[arg(long, default_value_t = 24)]
        numerator: u32,
        #[arg(long, default_value_t = 1)]
        denominator: u32,
        /// Stage width in pixels.
        #[arg(long, default_value_t = 1920)]
        width: u32,
        /// Stage height in pixels.
        #[arg(long, default_value_t = 1080)]
        height: u32,
        /// Stage background color RRGGBB or RRGGBBAA.
        #[arg(long, default_value = "FFFFFF")]
        background: String,
    },
    /// Change the stage size and/or background of a project.
    SetStage {
        path: PathBuf,
        #[arg(long)]
        width: Option<u32>,
        #[arg(long)]
        height: Option<u32>,
        #[arg(long)]
        background: Option<String>,
        /// Frames per second, from 0.01 to 240 (for example 24, 29.97 or 12.5).
        #[arg(long)]
        fps: Option<f64>,
    },
    /// Rename the first scene of a project.
    RenameScene { path: PathBuf, name: String },
    /// Add a sound file (WAV, MP3, Ogg Vorbis or FLAC) on a new layer.
    SoundImport(crate::project::SoundImportArgs),
    /// Play a sound longer or shorter at the same pitch: --percent of how long it was recorded.
    SoundStretch(crate::project::SoundStretchArgs),
    /// Bring a video in to draw over: its pictures (at --fps, one a frame from --frame) in a
    /// Graphic symbol on a new bottom layer, its sound in step ("sound" says if it was kept).
    /// Prints what it makes; refuses one too large, saying what would fit. Needs ffmpeg.
    VideoImport(crate::video::VideoImportArgs),
    /// Store the library's bitmaps as photos (JPEG, about a ninth of the room for video frames)
    /// or lossless, as Animate's Bitmap Properties do; every bitmap unless `--bitmap` names some.
    BitmapCompression(crate::bitmaps::BitmapCompressionArgs),
    /// Bring a Flash movie into a project, as File > Import > Import to Stage or Library.
    ImportInto(crate::project::ImportIntoArgs),
    /// Key a mouth Graphic to a voice, as Single Frame keyframes of its drawings.
    LipSync(crate::lipsync::LipSyncArgs),
    /// Read another art tool's pen profiles (Photoshop `.abr`, Krita `.kpp` or `.bundle`) and
    /// print them as Flare's brush presets, with notes of what the file held that does not map.
    /// The same reading the desktop app's File > Import > Import Brush Presets uses. With
    /// `--out` also writes them as Flare's portable brush-profile file.
    BrushImport(crate::brush::BrushImportArgs),
    /// The Library's pictures and videos: list, import, place as clips, trim, remove.
    Media {
        #[command(subcommand)]
        op: crate::media::MediaCommand,
    },
    /// List or import portable shader-graph assets.
    Shader {
        #[command(subcommand)]
        op: crate::shader::ShaderCommand,
    },
    /// How loud each sound is on every frame from its cue (`[low, high]` samples), to animate to.
    SoundWaveform {
        path: PathBuf,
        /// Only this sound, by name or id.
        #[arg(long)]
        sound: Option<String>,
    },
    /// Summarize a project.
    Info { path: PathBuf },
    /// Add a symbol to the library, optionally holding one filled rectangle (a name in use: refused).
    AddSymbol {
        path: PathBuf,
        name: String,
        /// graphic, movie clip or button.
        #[arg(long, value_parser = crate::symbol::kind_arg, default_value = "graphic")]
        kind: flare_document::SymbolKind,
        /// Rectangle as X Y WIDTH HEIGHT in document units.
        #[arg(long, num_args = 4, value_names = ["X", "Y", "W", "H"], allow_negative_numbers = true)]
        rect: Option<Vec<f64>>,
        /// Fill color RRGGBB or RRGGBBAA.
        #[arg(long, default_value = "000000")]
        color: String,
        /// Outline color RRGGBB or RRGGBBAA (no outline when omitted).
        #[arg(long)]
        stroke: Option<String>,
        /// Outline width in document units.
        #[arg(long, default_value_t = 2.0)]
        stroke_width: f64,
    },
    /// Draw a filled rectangle on the first layer of the first scene.
    DrawRect(crate::project::DrawRectArgs),
    /// Draw a shape through the corners given, as the Polygon tool does.
    DrawPolygon(crate::project::DrawPolygonArgs),
    /// Draw with the Pen, Oval or PolyStar tool: `draw pen`, `draw oval`, `draw polystar`.
    Draw {
        #[command(subcommand)]
        op: crate::draw_shapes::DrawCommand,
    },
    /// Magic Wand: pick the pixels of a bitmap whose color is like the one at each point (stage
    /// coordinates, in the first scene) and clear them, or with --keep clear all the others.
    MagicWand(crate::magic_wand::MagicWandArgs),
    /// Bend Edge: take hold of the merged line or shape edge nearest a stage point (first scene)
    /// and drag it to another, as the Selection tool does on the desktop: the edge curves through
    /// the drop and its ends stay; one undo step. No edge near the point is an error.
    BendEdge(crate::bend_edge::BendEdgeArgs),
    /// Move Corner: take hold of the end or corner of merged drawing nearest a stage point (first
    /// scene) and move it to another, as the Selection tool does on the desktop; every merged
    /// line that meets it there moves with it, so joined lines stay joined; one undo step. No end
    /// or corner near the point is an error.
    MoveCorner(crate::move_corner::MoveCornerArgs),
    /// Magnet: pull the lines and shapes near a stage point (first scene) toward another, most
    /// at the point and not at all at the edge of the circle, adding points where a line has too
    /// few to bend; one undo step. Nothing in reach is an error.
    Magnet(crate::magnet::MagnetArgs),
    /// Vector Eraser: take from the lines (first scene) a round tip along the points touches the
    /// stretch out to where other lines cross them (segment, the default), the shapes it touches
    /// whole, or those wholly inside a box or loop, at one frame; one undo step. Taking nothing
    /// is an error.
    VectorErase(crate::vector_erase::VectorEraseArgs),
    /// Brush: lay brush strokes through stage points on a layer of the first scene, as one undo step.
    Brush(project::BrushArgs),
    /// Blur: soften the bitmap under the first point along a stroke of stage points.
    Blur(project::BlendArgs),
    /// Smudge: push the colors of the bitmap under the first point along a stroke of stage points.
    Smudge(project::BlendArgs),
    /// Raster Brush: paint a color into a bitmap on a layer along a stroke of stage points,
    /// mixing in the colors there (a new bitmap the size of the stage when none is under the
    /// first point); one undo step.
    RasterBrush(project::RasterBrushArgs),
    /// Raster Erase: rub out the painting under a stroke of stage points, as the Eraser; one step.
    RasterErase(project::RasterEraseArgs),
    /// Convert to Bitmap: one keyframe's elements become one bitmap of how they look; one step.
    ConvertToBitmap(project::ToBitmapArgs),
    /// Freeze Effects for Export (or with --unfreeze put the keyframes back); one undo step.
    Freeze(project::FreezeArgs),
    /// Add editable text to a layer of the first scene.
    AddText {
        path: PathBuf,
        /// The words; \n starts a new line.
        text: String,
        #[arg(long, default_value_t = 0.0, allow_negative_numbers = true)]
        x: f64,
        #[arg(long, default_value_t = 0.0, allow_negative_numbers = true)]
        y: f64,
        /// A font family, or a comma-separated list; `flare fonts` lists the ones there are.
        #[arg(long, default_value = flare_text::DEFAULT_FAMILY)]
        family: String,
        #[arg(long, default_value_t = 24.0)]
        size: f32,
        #[arg(long)]
        bold: bool,
        #[arg(long)]
        italic: bool,
        #[arg(long, default_value = "000000")]
        color: String,
        #[arg(long, default_value_t = 0)]
        start: u32,
        #[arg(long, default_value_t = 1)]
        duration: u32,
        #[arg(long)]
        layer: Option<uuid::Uuid>,
        /// A font file (.ttf, .otf) to make known by its family name; repeatable.
        #[arg(long = "font-file")]
        font_files: Vec<PathBuf>,
        /// Do not download Google Fonts families the text names and this machine lacks; text
        /// in one falls back to the next family in its list.
        #[arg(long)]
        no_google_fonts: bool,
    },
    /// Change a text object: its words, font, place or color.
    SetText {
        path: PathBuf,
        /// The shape `add-text` reported.
        shape: uuid::Uuid,
        #[arg(long)]
        text: Option<String>,
        #[arg(long, allow_negative_numbers = true)]
        x: Option<f64>,
        #[arg(long, allow_negative_numbers = true)]
        y: Option<f64>,
        #[arg(long)]
        family: Option<String>,
        #[arg(long)]
        size: Option<f32>,
        #[arg(long)]
        bold: Option<bool>,
        #[arg(long)]
        italic: Option<bool>,
        #[arg(long)]
        color: Option<String>,
        /// A font file (.ttf, .otf) to make known by its family name; repeatable.
        #[arg(long = "font-file")]
        font_files: Vec<PathBuf>,
        /// Do not download Google Fonts families the text names and this machine lacks; text
        /// in one falls back to the next family in its list.
        #[arg(long)]
        no_google_fonts: bool,
    },
    /// Take text apart into plain outlines.
    BreakText { path: PathBuf, shape: uuid::Uuid },
    /// List the font families text can be set in.
    Fonts {
        /// A font file (.ttf, .otf) to make known by its family name; repeatable.
        #[arg(long = "font-file")]
        font_files: Vec<PathBuf>,
        /// Do not download Google Fonts families the text names and this machine lacks; text
        /// in one falls back to the next family in its list.
        #[arg(long)]
        no_google_fonts: bool,
    },
    /// Render the first scene: one frame as a PNG (the default), a JPEG, a BMP or a TGA, every frame
    /// as a looping GIF, or a video with its sound as an MP4 or a QuickTime movie (`mov`).
    Export {
        path: PathBuf,
        out: PathBuf,
        #[arg(long, value_enum, default_value_t = project::ExportFormat::Png)]
        format: project::ExportFormat,
        /// The frame to render (a still image only; default 0).
        #[arg(long)]
        frame: Option<u32>,
        /// Defaults to the stage width.
        #[arg(long)]
        width: Option<u32>,
        /// Defaults to the stage height.
        #[arg(long)]
        height: Option<u32>,
        /// Leave the stage colour out, so what is not drawn is see-through: PNG and the other
        /// still formats with alpha, SVG, PSD, GIF, APNG, animated WebP, WebM and MOV (ProRes
        /// 4444, through ffmpeg). JPEG, HDR, MP4, AVI, MKV, MPEG and FLV refuse it.
        #[arg(long)]
        transparent: bool,
        /// JPEG quality from 1 to 100 (JPEG only; default 90).
        #[arg(long, value_name = "1-100")]
        quality: Option<u8>,
    },
    /// Point the first scene's camera from a frame on (the camera layer is made when there is
    /// none). What is not given stays what the camera has at that frame.
    Camera(project::CameraArgs),
    /// Link instances with bones and pose the armature, as Animate's Bone tool and posing do.
    Bone {
        #[command(subcommand)]
        action: project::BoneAction,
    },
    /// List the armatures of the first scene at a frame: each joint, where it is posed, how far it
    /// is turned and the instance it carries.
    Bones {
        path: PathBuf,
        #[arg(long, default_value_t = 0)]
        frame: u32,
    },
    /// Keyframe interpolation: list the easings, evaluate a curve, set a keyframe's
    /// interpolation, make in-betweens.
    Tween {
        #[command(subcommand)]
        op: crate::tween::TweenCommand,
    },
    /// A Flash movie's ActionScript 3: list its classes, write one out, list its strings, and
    /// patch strings into a new movie (an old game's server address, say).
    Scripts {
        #[command(subcommand)]
        op: crate::scripts::ScriptsCommand,
    },
    /// Draw a line as the Line tool or the Pencil's modes do, or list the stroke styles.
    Stroke {
        #[command(subcommand)]
        op: crate::strokes::StrokeCommand,
    },
    /// Draw a stick figure on six layers, ready to animate.
    StickFigure(crate::stick_figure::StickFigureArgs),
    /// The interactive tours as data: each tour's steps, the widget each lights and its words.
    Tour(crate::tour::TourArgs),
    /// The game description: entities and components, gravity, runs under scripted input, export.
    Game {
        #[command(subcommand)]
        op: crate::game::GameCommand,
    },
    /// A layer's effects, as a node graph: list the kinds, show, add, set, connect, remove.
    Fx {
        #[command(subcommand)]
        op: crate::fx::FxCommand,
    },
    /// The reference mannequin: list what a figure can be, print one, place one on a layer.
    Mannequin {
        #[command(subcommand)]
        // Boxed: a figure's many options would make every command as large.
        op: Box<crate::mannequin::MannequinCommand>,
    },
    /// Keyboard shortcuts: list a set, export one as a file, check and import a file.
    Shortcuts {
        #[command(subcommand)]
        op: crate::shortcuts::ShortcutsCommand,
    },
    /// Add an empty layer to the first scene: just under `--under` (in its folder), or below
    /// the existing ones without it.
    AddLayer {
        path: PathBuf,
        name: String,
        /// Make a raster layer, which `raster-brush` paints and `raster-erase` rubs out in
        /// pixels; without it the layer is a vector layer.
        #[arg(long)]
        raster: bool,
        /// The layer to go just under. Under a folder the new layer follows everything in it;
        /// under a mask or a motion guide it follows the layer that one acts on.
        #[arg(long)]
        under: Option<uuid::Uuid>,
    },
    /// Edit Multiple Frames: move, scale and turn everything in frames `--from` to `--to` on the
    /// shown, unlocked layers (or `--layer` alone) together, about the middle of all of it, as
    /// one undo step.
    TransformFrames(project::TransformFramesArgs),
    /// Insert or remove frames and keyframes on a layer (default: the first layer).
    Frame {
        #[arg(value_enum)]
        op: project::FrameOperation,
        path: PathBuf,
        /// Zero-based frame the operation applies at (the first, for a range).
        #[arg(long)]
        at: u32,
        /// The last frame of the range, for `remove-frames`, `reverse-frames`, `move-frames`,
        /// `copy-frames`, `copy-drawing` and `mark-keyframe`; for `move-keyframe`, the frame the keyframe goes to.
        #[arg(long)]
        to: Option<u32>,
        /// For `move-frames`, `copy-frames` and `copy-drawing`: the frame they go to.
        #[arg(long)]
        dest: Option<u32>,
        #[arg(long)]
        layer: Option<uuid::Uuid>,
        /// Easing for `set-ease`, from -100 (starts slowly) to 100 (ends slowly).
        #[arg(long, allow_hyphen_values = true)]
        ease: Option<i8>,
        /// For `move-keyframe`, `move-frames`, `copy-frames`, `copy-drawing`: the layer they go to (default:
        /// their own).
        #[arg(long)]
        onto: Option<uuid::Uuid>,
        /// For `mark-keyframe`: red, orange, yellow, green, cyan, blue, purple, pink, an RRGGBB
        /// hex, or none to take the mark off.
        #[arg(long)]
        mark: Option<String>,
    },
    /// Rename, hide/show, lock/unlock, reorder, duplicate, delete or make transparent a layer;
    /// show all layers, or lock or hide all but one.
    Layer {
        #[arg(value_enum)]
        op: project::LayerOperation,
        path: PathBuf,
        #[arg(long)]
        layer: Option<uuid::Uuid>,
        /// New name, for `rename`.
        #[arg(long)]
        name: Option<String>,
        /// For `move`: the layer to go just above; without it, the layer goes to the bottom.
        #[arg(long)]
        before: Option<uuid::Uuid>,
        /// For `move`: the folder to go into (a folder above the new place); without it, the
        /// layer is taken out of any folder.
        #[arg(long)]
        folder: Option<uuid::Uuid>,
        /// For `opacity`: how opaque the stage draws the layer while editing, 0 to 100 (100 is
        /// opaque; exports always draw it whole).
        #[arg(long)]
        percent: Option<u8>,
        /// For `blend`: how the layer is mixed with the layers under it: normal, multiply,
        /// screen, overlay, darken, lighten, color-dodge, color-burn, hard-light, soft-light,
        /// difference, exclusion, hue, saturation, color, luminosity or add.
        #[arg(long)]
        mode: Option<String>,
    },
    /// Import an XFL, .fla, .swf, Moho, BVH or Toonz file as a project, listing what was lost.
    Import { source: PathBuf, out: PathBuf },
    /// Import numbered PNG files, or a folder of them, as one layer with a keyframe each.
    ImportSequence(crate::sequence::SequenceArgs),
    /// Convert a project to the format OUT's ending says: .fla, .xfl (a folder with the .xfl stub
    /// inside) or .flare, as Save As does. The source can be any of them (or a .swf to read). An
    /// Animate document that was not edited is written back as the original.
    Convert {
        source: PathBuf,
        out: PathBuf,
        /// Replace OUT if it exists (the old file is kept until the new one is whole).
        #[arg(long)]
        force: bool,
    },
    /// Export a project as an XFL folder, or a zipped .fla when OUT ends in .fla.
    ExportXfl { path: PathBuf, out: PathBuf },
    #[command(subcommand)]
    Fill(crate::fill::FillCommand),
    /// Bend vector artwork with a grid or a bend line, on an instance or a keyframe.
    #[command(subcommand)]
    Deform(crate::deform::DeformCommand),
    /// Layer parenting: make a layer follow the symbol instance on another layer.
    Parent(crate::parent::ParentArgs),
    /// A symbol's kind and how an instance plays it.
    Symbol {
        #[command(subcommand)]
        op: crate::symbol::SymbolCommand,
    },
    /// Skeleton rigs for symbols: bones, keyed poses, IK, evaluation.
    Rig {
        #[command(subcommand)]
        op: crate::symbol::RigCmd,
    },
    /// Publish a project as a SWF. Symbols are kept as sprites; tweens are baked into per-frame
    /// positions and shapes.
    PublishSwf {
        path: PathBuf,
        out: PathBuf,
        /// Write an uncompressed SWF.
        #[arg(long)]
        no_compress: bool,
    },
    /// Publish a project as one HTML5 Canvas page that plays it in a browser. Frames are baked
    /// (tweens and symbols are flattened). The options are Animate's Publish Settings.
    PublishHtml5 {
        path: PathBuf,
        out: PathBuf,
        /// Stop on the last frame instead of looping the timeline.
        #[arg(long)]
        no_loop: bool,
        /// Leave the stage at the top left instead of centering it.
        #[arg(long)]
        no_center: bool,
        /// Scale the stage to fit the browser window.
        #[arg(long)]
        responsive: bool,
    },
    /// Play the project in an external Ruffle (Test Movie) and wait for it to close.
    TestMovie {
        path: PathBuf,
        /// The Ruffle executable (default: $FLARE_RUFFLE, then `ruffle` on PATH).
        #[arg(long)]
        ruffle: Option<PathBuf>,
    },
    /// Open the desktop app, on the given projects if any (the app is found next to this program,
    /// on PATH, or at $FLARE_DESKTOP).
    Open { paths: Vec<PathBuf> },
    /// The frame picker: list the first scene's frames from `--first`, up to `--count`, each
    /// with how many layers start a keyframe there and whether it shows art.
    Frames(crate::frames::FramesArgs),
    /// Where a frame request leads: a zero-based number, or first, last, next, previous,
    /// next-keyframe or previous-keyframe, from frame `--from`.
    Goto(crate::frames::GotoArgs),
    /// Evaluate one frame and print the placed instances.
    Eval(crate::frames::EvalArgs),
    /// Render a frame range to numbered PNGs (default: the whole first scene).
    ExportFrames {
        path: PathBuf,
        directory: PathBuf,
        #[arg(long, default_value_t = 0)]
        start: u32,
        /// Last frame, inclusive.
        #[arg(long)]
        end: Option<u32>,
        #[arg(long)]
        width: Option<u32>,
        #[arg(long)]
        height: Option<u32>,
        #[arg(long)]
        transparent: bool,
    },
    /// Lay a frame range out as a transparent PNG sprite sheet with a JSON atlas beside it.
    ExportSprites {
        path: PathBuf,
        /// The sheet (`.png`); the atlas is written next to it as `.json`.
        out: PathBuf,
        #[arg(long, default_value_t = 0)]
        start: u32,
        /// Last frame, inclusive.
        #[arg(long)]
        end: Option<u32>,
        /// Frames per row (default: about square).
        #[arg(long)]
        columns: Option<u32>,
    },
    /// Place a symbol instance on the first layer of the first scene.
    Place(project::PlaceArgs),
}
