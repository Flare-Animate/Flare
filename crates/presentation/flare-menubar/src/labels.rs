//! What each menu item is called right now. Most have one name; those that toggle something have
//! two, and which one shows depends on the state of the thing they toggle.

use std::sync::OnceLock;

use flare_i18n::{Language, Translator};

use crate::MenuAction;

/// The state the labels of the toggling items depend on, as the workspace sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LabelState {
    /// The selected frames have a motion tween, or a shape tween.
    pub motion_tween: bool,
    pub shape_tween: bool,
    pub playing: bool,
    /// The active layer is shown, locked, a mask, a motion guide.
    pub layer_visible: bool,
    pub layer_locked: bool,
    pub layer_mask: bool,
    pub layer_guide: bool,
    pub text_bold: bool,
    pub text_italic: bool,
    pub guides_shown: bool,
    pub onion_on: bool,
    /// Edit Multiple Frames is on.
    pub multiple_frames: bool,
    pub outline_mode: bool,
    /// Artwork off the stage shows.
    pub pasteboard_shown: bool,
    pub rulers_shown: bool,
    pub grid_shown: bool,
    pub snapping: bool,
    /// Snap Align: on, what it lines up with, and the reach in use (0 close, 1 normal, 2 distant).
    pub snap_align: bool,
    pub snap_align_edges: bool,
    pub snap_align_centers: bool,
    pub snap_align_tolerance: u8,
    pub loop_playback: bool,
    pub muted: bool,
    /// Exports leave the stage colour out, so what is not drawn is see-through.
    pub transparent_export: bool,
}

impl Default for LabelState {
    /// Nothing is on, except that a layer with nothing to ask is taken to be shown and the
    /// pasteboard shows.
    fn default() -> Self {
        Self {
            motion_tween: false,
            shape_tween: false,
            playing: false,
            layer_visible: true,
            layer_locked: false,
            layer_mask: false,
            layer_guide: false,
            text_bold: false,
            text_italic: false,
            guides_shown: false,
            onion_on: false,
            multiple_frames: false,
            outline_mode: false,
            // The workspace shows the pasteboard until it is hidden, as Animate does.
            pasteboard_shown: true,
            rulers_shown: false,
            grid_shown: false,
            snapping: false,
            snap_align: false,
            snap_align_edges: true,
            snap_align_centers: true,
            snap_align_tolerance: 1,
            loop_playback: false,
            muted: false,
            transparent_export: false,
        }
    }
}

impl MenuAction {
    /// The key of the menu item's name for `state`, in the interface's message files. A toggling
    /// item has two keys, `-on` and `-off`, named for the state that picks them.
    pub fn label_key(self, state: &LabelState) -> &'static str {
        match self {
            Self::ToggleMotionTween => {
                if state.motion_tween {
                    "menu-item-toggle-motion-tween-on"
                } else {
                    "menu-item-toggle-motion-tween-off"
                }
            }
            Self::ToggleShapeTween => {
                if state.shape_tween {
                    "menu-item-toggle-shape-tween-on"
                } else {
                    "menu-item-toggle-shape-tween-off"
                }
            }
            Self::PlayPause => {
                if state.playing {
                    "menu-item-play-pause-on"
                } else {
                    "menu-item-play-pause-off"
                }
            }
            Self::ToggleLayerVisible => {
                if state.layer_visible {
                    "menu-item-toggle-layer-visible-on"
                } else {
                    "menu-item-toggle-layer-visible-off"
                }
            }
            Self::ToggleLayerLocked => {
                if state.layer_locked {
                    "menu-item-toggle-layer-locked-on"
                } else {
                    "menu-item-toggle-layer-locked-off"
                }
            }
            Self::ToggleLayerMask => {
                if state.layer_mask {
                    "menu-item-toggle-layer-mask-on"
                } else {
                    "menu-item-toggle-layer-mask-off"
                }
            }
            Self::ToggleLayerGuide => {
                if state.layer_guide {
                    "menu-item-toggle-layer-guide-on"
                } else {
                    "menu-item-toggle-layer-guide-off"
                }
            }
            Self::TextBold => {
                if state.text_bold {
                    "menu-item-text-bold-on"
                } else {
                    "menu-item-text-bold-off"
                }
            }
            Self::TextItalic => {
                if state.text_italic {
                    "menu-item-text-italic-on"
                } else {
                    "menu-item-text-italic-off"
                }
            }
            Self::ToggleTransparentExport => {
                if state.transparent_export {
                    "menu-item-transparent-export-on"
                } else {
                    "menu-item-transparent-export-off"
                }
            }
            Self::ToggleGuides => {
                if state.guides_shown {
                    "menu-item-toggle-guides-on"
                } else {
                    "menu-item-toggle-guides-off"
                }
            }
            Self::ToggleOnionSkin => {
                if state.onion_on {
                    "menu-item-toggle-onion-skin-on"
                } else {
                    "menu-item-toggle-onion-skin-off"
                }
            }
            Self::ToggleEditMultipleFrames => {
                if state.multiple_frames {
                    "menu-item-toggle-multiple-frames-on"
                } else {
                    "menu-item-toggle-multiple-frames-off"
                }
            }
            Self::ToggleOutlineMode => {
                if state.outline_mode {
                    "menu-item-toggle-outline-mode-on"
                } else {
                    "menu-item-toggle-outline-mode-off"
                }
            }
            Self::TogglePasteboard => {
                if state.pasteboard_shown {
                    "menu-item-toggle-pasteboard-on"
                } else {
                    "menu-item-toggle-pasteboard-off"
                }
            }
            Self::ToggleRulers => {
                if state.rulers_shown {
                    "menu-item-toggle-rulers-on"
                } else {
                    "menu-item-toggle-rulers-off"
                }
            }
            Self::ToggleGrid => {
                if state.grid_shown {
                    "menu-item-toggle-grid-on"
                } else {
                    "menu-item-toggle-grid-off"
                }
            }
            Self::ToggleSnap => {
                if state.snapping {
                    "menu-item-toggle-snap-on"
                } else {
                    "menu-item-toggle-snap-off"
                }
            }
            Self::ToggleSnapAlign => {
                if state.snap_align {
                    "menu-item-toggle-snap-align-on"
                } else {
                    "menu-item-toggle-snap-align-off"
                }
            }
            Self::ToggleSnapAlignEdges => {
                if state.snap_align_edges {
                    "menu-item-toggle-snap-align-edges-on"
                } else {
                    "menu-item-toggle-snap-align-edges-off"
                }
            }
            Self::ToggleSnapAlignCenters => {
                if state.snap_align_centers {
                    "menu-item-toggle-snap-align-centers-on"
                } else {
                    "menu-item-toggle-snap-align-centers-off"
                }
            }
            Self::SnapAlignClose => snap_reach_key("close", state.snap_align_tolerance == 0),
            Self::SnapAlignNormal => snap_reach_key("normal", state.snap_align_tolerance == 1),
            Self::SnapAlignDistant => snap_reach_key("distant", state.snap_align_tolerance == 2),
            Self::ToggleLoop => {
                if state.loop_playback {
                    "menu-item-toggle-loop-on"
                } else {
                    "menu-item-toggle-loop-off"
                }
            }
            Self::ToggleMute => {
                if state.muted {
                    "menu-item-toggle-mute-on"
                } else {
                    "menu-item-toggle-mute-off"
                }
            }
            Self::ToggleObjectDrawing => "menu-item-toggle-object-drawing",
            Self::Open => "menu-item-open",
            Self::ImportImage => "menu-item-import-image",
            Self::ImportSound => "menu-item-import-sound",
            Self::ImportVideo => "menu-item-import-video",
            Self::ImportImageSequence => "menu-item-import-image-sequence",
            Self::MovieScripts => "menu-mock-movie-scripts",
            Self::ImportBrushProfiles => "menu-item-import-brushes",
            Self::ImportToStage => "menu-item-import-to-stage",
            Self::ImportToLibrary => "menu-item-import-to-library",
            Self::NewLayer => "menu-item-new-layer",
            Self::NewRasterLayer => "menu-item-new-raster-layer",
            Self::NewLayerFolder => "menu-item-new-layer-folder",
            Self::InsertStickFigure => "menu-item-insert-stick-figure",
            Self::InsertRiggedStickFigure => "menu-item-insert-rigged-stick-figure",
            Self::New => "menu-item-new",
            Self::SaveAll => "menu-item-save-all",
            Self::OpenRecent => "menu-item-open-recent",
            Self::PublishSettings => "menu-item-publish-settings",
            Self::Close => "menu-item-close",
            Self::Revert => "menu-item-revert",
            Self::ExportImage => "menu-item-export-image",
            Self::ExportMovie => "menu-item-export-movie",
            Self::ExportFla => "menu-item-export-fla",
            Self::ExportSvg => "menu-item-export-svg",
            Self::ExportSpriteSheet => "menu-item-export-sprite-sheet",
            Self::Save => "menu-item-save",
            Self::SaveAs => "menu-item-save-as",
            Self::Quit => "menu-item-quit",
            Self::Undo => "menu-item-undo",
            Self::Redo => "menu-item-redo",
            Self::Delete => "menu-item-delete",
            Self::Duplicate => "menu-item-duplicate",
            Self::Copy => "menu-item-copy",
            Self::Cut => "menu-item-cut",
            Self::SelectAll => "menu-item-select-all",
            Self::DeselectAll => "menu-item-deselect-all",
            Self::Rewind => "menu-item-rewind",
            Self::GoToEnd => "menu-item-go-to-end",
            Self::StepForward => "menu-item-step-forward",
            Self::StepBackward => "menu-item-step-backward",
            Self::ActualSize => "menu-item-actual-size",
            Self::CopyFrames => "menu-item-copy-frames",
            Self::PasteFrames => "menu-item-paste-frames",
            Self::CutFrames => "menu-item-cut-frames",
            Self::SelectAllFrames => "menu-item-select-all-frames",
            Self::ReverseFrames => "menu-item-reverse-frames",
            Self::FreezeEffects => "menu-item-freeze-effects",
            Self::UnfreezeEffects => "menu-item-unfreeze-effects",
            Self::SplitSound => "menu-item-split-sound",
            Self::Paste => "menu-item-paste",
            Self::PasteInPlace => "menu-item-paste-in-place",
            Self::FlipHorizontal => "menu-item-flip-horizontal",
            Self::FlipVertical => "menu-item-flip-vertical",
            Self::RotateClockwise => "menu-item-rotate-clockwise",
            Self::RotateCounterclockwise => "menu-item-rotate-counterclockwise",
            Self::ScaleUp => "menu-item-scale-up",
            Self::ScaleDown => "menu-item-scale-down",
            Self::ConvertToSymbol => "menu-item-convert-to-symbol",
            Self::ConvertToBitmap => "menu-item-convert-to-bitmap",
            Self::Group => "menu-item-group",
            Self::BringToFront => "menu-item-bring-to-front",
            Self::BringForward => "menu-item-bring-forward",
            Self::SendBackward => "menu-item-send-backward",
            Self::SendToBack => "menu-item-send-to-back",
            Self::Ungroup => "menu-item-ungroup",
            Self::BreakApart => "menu-item-break-apart",
            Self::CombineUnion => "menu-item-combine-union",
            Self::CombineIntersect => "menu-item-combine-intersect",
            Self::CombinePunch => "menu-item-combine-punch",
            Self::CombineCrop => "menu-item-combine-crop",
            Self::Publish => "menu-item-publish",
            Self::DocumentSettings => "menu-item-document-settings",
            Self::Preferences => "menu-item-preferences",
            Self::ToolSubselection => "menu-item-tool-subselection",
            Self::ToolFreeTransform => "menu-item-tool-free-transform",
            Self::EditSymbol => "menu-item-edit-symbol",
            Self::ExitSymbol => "menu-item-exit-symbol",
            Self::FindReplace => "menu-item-find-replace",
            Self::ToolSelect => "menu-item-tool-select",
            Self::ToolRectangle => "menu-item-tool-rectangle",
            Self::ToolEllipse => "menu-item-tool-ellipse",
            Self::ToolLine => "menu-item-tool-line",
            Self::ToolPen => "menu-item-tool-pen",
            Self::ToolText => "menu-item-tool-text",
            Self::ToolHand => "menu-item-tool-hand",
            Self::ToolRotateView => "menu-item-tool-rotate-view",
            Self::ToolZoom => "menu-item-tool-zoom",
            Self::ToolEyedropper => "menu-item-tool-eyedropper",
            Self::ToolBucket => "menu-item-tool-bucket",
            Self::ToolInkBottle => "menu-item-tool-ink-bottle",
            Self::ToolEraser => "menu-item-tool-eraser",
            Self::ToolPolyStar => "menu-item-tool-poly-star",
            Self::ToolPolygon => "menu-item-tool-polygon",
            Self::ToolLasso => "menu-item-tool-lasso",
            Self::ToolPencil => "menu-item-tool-pencil",
            Self::ToolPaintBrush => "menu-item-tool-paint-brush",
            Self::ToolBrush => "menu-item-tool-brush",
            Self::ToolRuler => "menu-item-tool-ruler",
            Self::ToolMirror => "menu-item-tool-mirror",
            Self::ToolMagnet => "menu-item-tool-magnet",
            Self::ToolAssetWarp => "menu-item-tool-asset-warp",
            Self::ToolWidth => "menu-item-tool-width",
            Self::ToolGradientTransform => "menu-item-tool-gradient-transform",
            Self::ToolWarp => "menu-item-tool-warp",
            Self::ToolBendLine => "menu-item-tool-bend-line",
            Self::MirrorCopyHorizontal => "menu-item-mirror-copy-horizontal",
            Self::MirrorCopyVertical => "menu-item-mirror-copy-vertical",
            Self::ZoomIn => "menu-item-zoom-in",
            Self::ZoomOut => "menu-item-zoom-out",
            Self::ZoomFit => "menu-item-zoom-fit",
            Self::InsertFrame => "menu-item-insert-frame",
            Self::RemoveFrame => "menu-item-remove-frame",
            Self::InsertKeyframe => "menu-item-insert-keyframe",
            Self::InsertBlankKeyframe => "menu-item-insert-blank-keyframe",
            Self::ClearKeyframe => "menu-item-clear-keyframe",
            Self::ConvertToKeyframes => "menu-item-convert-to-keyframes",
            Self::MoveLayerUp => "menu-item-move-layer-up",
            Self::MoveLayerDown => "menu-item-move-layer-down",
            Self::DeleteLayer => "menu-item-delete-layer",
            Self::ResetLayout => "menu-item-reset-layout",
            Self::NewSymbol => "menu-item-new-symbol",
            Self::TextLarger => "menu-item-text-larger",
            Self::TextSmaller => "menu-item-text-smaller",
            Self::IncrementInstances => "menu-item-increment-instances",
            Self::AddInstanceToSymbol => "menu-item-add-instance-to-symbol",
            Self::BakeTransform => "menu-item-bake-transform",
            Self::RemoveTransform => "menu-item-remove-transform",
            Self::Distort => "menu-item-distort",
            Self::Envelope => "menu-item-envelope",
            Self::SmoothShape => "menu-item-smooth-shape",
            Self::UnionShapes => "menu-item-union-shapes",
            Self::ExpandFill => "menu-item-expand-fill",
            Self::SoftenFillEdges => "menu-item-soften-fill-edges",
            Self::ConvertLinesToFills => "menu-item-convert-lines-to-fills",
            Self::AddShapeHint => "menu-item-add-shape-hint",
            Self::RemoveAllShapeHints => "menu-item-remove-all-shape-hints",
            Self::SwapColors => "menu-item-swap-colors",
            Self::WorkspaceEssentials => "menu-item-workspace-essentials",
            Self::WorkspaceAnimator => "menu-item-workspace-animator",
            Self::WorkspaceDesigner => "menu-item-workspace-designer",
            Self::WorkspaceClassic => "menu-item-workspace-classic",
            Self::WorkspaceGame => "menu-item-workspace-game",
            Self::WorkspaceDrawing => "menu-item-workspace-drawing",
            Self::WorkspaceRigging => "menu-item-workspace-rigging",
            Self::WorkspaceCompositing => "menu-item-workspace-compositing",
            Self::WorkspaceSmallScreen => "menu-item-workspace-small-screen",
            Self::CommandPalette => "menu-item-command-palette",
            Self::ShowSwatches => "menu-item-show-swatches",
            Self::ShowMannequin => "menu-item-show-mannequin",
            Self::ToggleMannequinOnStage => "menu-item-mannequin-on-stage",
            Self::PlaceMannequinUnder => "menu-item-mannequin-under",
            Self::PlaceMannequinOnLayer => "menu-item-mannequin-on-layer",
            Self::ImportMannequinModel => "menu-item-mannequin-import-model",
            Self::NextMannequinModel => "menu-item-mannequin-next-model",
            Self::ShowEffects => "menu-item-show-effects",
            Self::ShowShaders => "menu-item-show-shaders",
            Self::ShowRigs => "menu-item-show-rigs",
            Self::ShowStopMotion => "menu-item-show-stop-motion",
            Self::ShowGame => "menu-item-show-game",
            Self::ShowGameHierarchy => "menu-item-show-game-hierarchy",
            Self::ShowGameAssets => "menu-item-show-game-assets",
            Self::ShowGameInspector => "menu-item-show-game-inspector",
            Self::ShowGameEvents => "menu-item-show-game-events",
            Self::ShowLayerDepth => "menu-item-show-layer-depth",
            Self::ShowMovieExplorer => "menu-item-show-movie-explorer",
            Self::ClearGuides => "menu-item-clear-guides",
            Self::About => "menu-item-about",
            Self::Learn => "menu-item-learn",
            Self::KeyboardShortcuts => "menu-item-keyboard-shortcuts",
            Self::ShowProperties => "menu-item-show-properties",
            Self::ShowLibrary => "menu-item-show-library",
            Self::ShowColor => "menu-item-show-color",
            Self::ShowAlign => "menu-item-show-align",
            Self::ShowTransform => "menu-item-show-transform",
            Self::ShowHistory => "menu-item-show-history",
            Self::ShowTimeline => "menu-item-show-timeline",
            Self::ShowOutput => "menu-item-show-output",
            Self::ShowInfo => "menu-item-show-info",
            Self::ShowHome => "menu-item-show-home",
            Self::TestMovie => "menu-item-test-movie",
        }
    }

    /// The menu item's name in English, for a surface with no translator and for the tests.
    pub fn label(self, state: &LabelState) -> String {
        english().text(self.label_key(state))
    }
}

/// The key of a menu's title (`File`) in the message files.
pub fn title_key(title: &str) -> String {
    slug_key("menu-title-", title)
}

/// The key of a menu inside a menu (`Import`).
pub fn submenu_key(title: &str) -> String {
    slug_key("menu-submenu-", title)
}

/// The key of a planned command that does not exist yet (`Scene`).
pub fn mock_key(name: &str) -> String {
    slug_key("menu-mock-", name)
}

/// `prefix` and the English name lowercased with its words joined by hyphens, so the layout keeps
/// its English names (they read well in tests and in code) and the files still have keys.
fn slug_key(prefix: &str, name: &str) -> String {
    let words: Vec<String> = name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    format!("{prefix}{}", words.join("-"))
}

fn english() -> &'static Translator {
    static ENGLISH: OnceLock<Translator> = OnceLock::new();
    ENGLISH.get_or_init(|| Translator::new(Language::English))
}

/// The key of a Snap Align reach, marked when it is the one in use.
fn snap_reach_key(reach: &str, in_use: bool) -> &'static str {
    match (reach, in_use) {
        ("close", true) => "menu-item-snap-align-close-on",
        ("close", false) => "menu-item-snap-align-close-off",
        ("normal", true) => "menu-item-snap-align-normal-on",
        ("normal", false) => "menu-item-snap-align-normal-off",
        ("distant", true) => "menu-item-snap-align-distant-on",
        _ => "menu-item-snap-align-distant-off",
    }
}
