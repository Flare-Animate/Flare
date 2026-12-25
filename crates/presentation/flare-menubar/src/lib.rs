//! The menu bar: every command a person can invoke ([`MenuAction`]), the menus they sit in and in
//! what order ([`MENU_LAYOUT`]), their shortcuts and their icons. It is shared by every surface
//! that shows a menu (the native macOS menu bar, the in-window menu on other platforms) and knows
//! nothing of a window or a document: a surface asks the workspace whether an action is enabled,
//! what to call it right now, and to perform it, so behaviour cannot drift between them.
#![forbid(unsafe_code)]

mod all;
mod ids;
mod labels;
mod menu;
mod meta;
mod shortcuts;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod translation_tests;

pub use labels::{LabelState, mock_key, submenu_key, title_key};
pub use menu::{MENU_LAYOUT, MenuEntry, OFF_MENU, all_entries};
pub use shortcuts::{
    Accelerator, AnimateImport, Conflict, DEFAULT_SET, MAX_ANIMATE_SHORTCUT_BYTES,
    MAX_KEYS_PER_COMMAND, MAX_SEARCH_CHARS, MAX_SHORTCUT_FILE_BYTES, SHORTCUT_SET_IDS,
    ShortcutEdit, ShortcutError, ShortcutMap, ShortcutQuery, Skipped, set_bindings,
};

/// A user-invokable command. Variants map one-to-one onto menu items.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MenuAction {
    Open,
    New,
    Close,
    Revert,
    SaveAll,
    OpenRecent,
    PublishSettings,
    /// File > Import > Import Image: a picture into the Library and onto a new layer at the
    /// playhead, as Import Sound and Import Video bring theirs.
    ImportImage,
    ImportSound,
    /// File > Import > Import Video: a movie on a layer of its own, to draw over.
    ImportVideo,
    /// Numbered pictures as one layer with a keyframe each.
    ImportImageSequence,
    /// A movie's ActionScript 3 read in a window (Debug > Movie Scripts).
    MovieScripts,
    /// File > Import > Import Brush Presets: another art tool's pen profiles
    /// (Photoshop `.abr`, Krita `.kpp` or `.bundle`) onto the brush list.
    ImportBrushProfiles,
    /// File > Import > Import to Stage: a Flash movie (or another file Flare imports) brought
    /// into this document as a symbol, placed on a new layer at the playhead.
    ImportToStage,
    /// File > Import > Import to Library: the same, into the library only.
    ImportToLibrary,
    ExportImage,
    ExportMovie,
    ExportFla,
    ExportSvg,
    /// File > Export > Export Sprite Sheet: every frame on one picture, with its JSON atlas.
    ExportSpriteSheet,
    /// Leave the stage colour out of exported pictures and movies, or put it back.
    ToggleTransparentExport,
    Save,
    SaveAs,
    Quit,
    Undo,
    Redo,
    Delete,
    Copy,
    Paste,
    Duplicate,
    ConvertToSymbol,
    /// Turn the selected shapes, instances and bitmaps of one keyframe into one bitmap.
    ConvertToBitmap,
    Group,
    BringToFront,
    BringForward,
    SendBackward,
    SendToBack,
    Ungroup,
    BreakApart,
    CombineUnion,
    CombineIntersect,
    CombinePunch,
    CombineCrop,
    Publish,
    DocumentSettings,
    Preferences,
    EditSymbol,
    ExitSymbol,
    /// Edit > Find and Replace: the panel that finds and replaces text, fonts, colours and
    /// symbols.
    FindReplace,
    ToolSelect,
    ToolSubselection,
    ToolFreeTransform,
    ToolRectangle,
    ToolEllipse,
    ToolLine,
    ToolPen,
    ToolText,
    ToolHand,
    /// Turn the stage view; a tap of Alt (Option) alone picks it and shows its dial.
    ToolRotateView,
    ToolZoom,
    ToolEyedropper,
    ToolBucket,
    ToolInkBottle,
    ToolEraser,
    ToolPolyStar,
    /// The Polygon tool: click the corners of a shape.
    ToolPolygon,
    ToolLasso,
    ToolPencil,
    /// The Paint Brush: a variable-width line in the stroke colour, shaped with the Width tool.
    ToolPaintBrush,
    ToolBrush,
    ToolRuler,
    ToolMirror,
    ToolMagnet,
    ToolAssetWarp,
    ToolWidth,
    ToolGradientTransform,
    ToolWarp,
    ToolBendLine,
    MirrorCopyHorizontal,
    MirrorCopyVertical,
    Cut,
    SelectAll,
    DeselectAll,
    Rewind,
    GoToEnd,
    StepForward,
    StepBackward,
    ActualSize,
    InsertFrame,
    CopyFrames,
    PasteFrames,
    CutFrames,
    SelectAllFrames,
    ReverseFrames,
    /// Freeze the selected keyframes' effects and deformers into what a SWF can hold.
    FreezeEffects,
    /// Put back the keyframes a freeze replaced.
    UnfreezeEffects,
    /// Splits the sound under the playhead in two at that frame (F3).
    SplitSound,
    RemoveFrame,
    InsertKeyframe,
    InsertBlankKeyframe,
    ClearKeyframe,
    ToggleMotionTween,
    ToggleShapeTween,
    PlayPause,
    ToggleLayerVisible,
    ToggleLayerLocked,
    ToggleLayerMask,
    ToggleLayerGuide,
    NewLayer,
    /// A new raster layer, painted in pixels, above the others.
    NewRasterLayer,
    NewLayerFolder,
    MoveLayerUp,
    MoveLayerDown,
    DeleteLayer,
    ResetLayout,
    ToggleOnionSkin,
    /// Edit Multiple Frames: every keyframe in a range of frames shows and is edited at once.
    ToggleEditMultipleFrames,
    ToggleRulers,
    ToggleGrid,
    ToggleSnap,
    /// View > Snapping > Snap Align: smart guides while a selection moves.
    ToggleSnapAlign,
    /// Snap Align lines up with the edges of the artwork around a selection.
    ToggleSnapAlignEdges,
    /// Snap Align lines up with the centres of the artwork around a selection.
    ToggleSnapAlignCenters,
    /// Snap Align's reach: Must Be Close, Normal or Can Be Distant (3, 6 and 12 screen pixels).
    SnapAlignClose,
    SnapAlignNormal,
    SnapAlignDistant,
    ToggleLoop,
    ToggleMute,
    /// Object Drawing on the drawing tools: on, each shape is a drawing object of its own; off,
    /// Merge Drawing, where shapes on a layer cut and join each other.
    ToggleObjectDrawing,
    /// Insert > Stick Figure: a head, body, arms and legs on six new layers, ready to animate.
    InsertStickFigure,
    /// Insert > Stick Figure with Rig: the same figure as limb symbols and a rig, which the Rigs
    /// panel poses.
    InsertRiggedStickFigure,
    TestMovie,
    ZoomIn,
    ZoomOut,
    ZoomFit,
    FlipHorizontal,
    FlipVertical,
    RotateClockwise,
    RotateCounterclockwise,
    ScaleUp,
    ScaleDown,
    ShowProperties,
    ShowLibrary,
    ShowColor,
    ShowAlign,
    ShowTransform,
    ShowHistory,
    ShowTimeline,
    ShowOutput,
    ShowHome,
    ShowInfo,
    /// Help > Learn: the short lessons on the Home page.
    Learn,
    About,
    KeyboardShortcuts,
    ToggleOutlineMode,
    /// Show or hide artwork off the stage (Animate's View > Pasteboard).
    TogglePasteboard,
    NewSymbol,
    PasteInPlace,
    ToggleGuides,
    ClearGuides,
    ConvertToKeyframes,
    TextBold,
    TextItalic,
    TextLarger,
    TextSmaller,
    /// The three library commands of Animate's own toolbar scripts (issue #11).
    IncrementInstances,
    AddInstanceToSymbol,
    BakeTransform,
    /// Modify > Transform > Remove Transform: an instance back to its own size, unrotated.
    RemoveTransform,
    /// Modify > Transform > Distort: a frame round the selected shapes, dragged by its handles.
    Distort,
    /// Modify > Transform > Envelope: a mesh of handles round the selected shapes, dragged to bend them.
    Envelope,
    /// Modify > Shape > Smooth: the selected drawing softened into curves.
    SmoothShape,
    /// Modify > Shape > Union: the selected pieces of drawing joined into one, as Animate's
    /// Combine Objects > Union does.
    UnionShapes,
    /// Modify > Shape > Expand Fill: the selected fills grow by a distance.
    ExpandFill,
    /// Modify > Shape > Soften Fill Edges: the selected fills get a soft edge in bands.
    SoftenFillEdges,
    /// Modify > Shape > Convert Lines to Fills: each selected line becomes a filled outline.
    ConvertLinesToFills,
    /// Modify > Shape > Add Shape Hint: a hint on the shape tween at the playhead.
    AddShapeHint,
    /// Modify > Shape > Remove All Hints: every shape hint of the shape tween at the playhead.
    RemoveAllShapeHints,
    /// The fill and stroke colors swapped, as the button under the color wells does.
    SwapColors,
    /// Window > Workspaces: switch to a built-in workspace (Animate's names).
    WorkspaceEssentials,
    WorkspaceAnimator,
    WorkspaceDesigner,
    WorkspaceClassic,
    WorkspaceGame,
    WorkspaceDrawing,
    WorkspaceRigging,
    WorkspaceCompositing,
    WorkspaceSmallScreen,
    /// Help > Find a Command: a field that finds any command by its name, id or keys, and runs it.
    CommandPalette,
    /// Window > Swatches.
    ShowSwatches,
    /// Window > Mannequin: the posable figure to draw from.
    ShowMannequin,
    /// View > Mannequin > Show on the Stage: the figure over the stage, never exported.
    ToggleMannequinOnStage,
    /// View > Mannequin > Insert Under the Drawing: the figure as a locked guide at the bottom.
    PlaceMannequinUnder,
    /// View > Mannequin > Insert on a New Layer: the figure as a picture on a layer at the top.
    PlaceMannequinOnLayer,
    /// View > Mannequin > Import Model...: a model of your own for the figure to wear.
    ImportMannequinModel,
    /// View > Mannequin > Next Model: the built-in body, then each model of the project in turn.
    NextMannequinModel,
    /// Window > Effects: the active layer's effects as a node graph.
    ShowEffects,
    ShowShaders,
    /// Window > Rigs: the skeleton rig of a library symbol.
    ShowRigs,
    /// Window > Stop Motion: the project's capture session.
    ShowStopMotion,
    ShowGame,
    ShowGameHierarchy,
    ShowGameAssets,
    ShowGameInspector,
    ShowGameEvents,
    ShowLayerDepth,
    ShowMovieExplorer,
}
