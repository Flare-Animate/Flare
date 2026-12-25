//! What a menu action shows next to its name: shortcut, tool key and icon.

use super::*;

impl MenuAction {
    /// The keyboard shortcut in muda's syntax (`CmdOrCtrl+O`), or `None`. This is the one table:
    /// the native menu registers these, and the in-window menu shows them.
    ///
    /// Single letters are never shortcuts here: a native menu would take them before a text field
    /// could. Tool keys are handled by the workspace itself, only when nothing is being typed.
    pub fn shortcut(self) -> Option<&'static str> {
        Some(match self {
            Self::Open => "CmdOrCtrl+O",
            Self::Save => "CmdOrCtrl+S",
            Self::SaveAs => "CmdOrCtrl+Shift+S",
            Self::AddShapeHint => "CmdOrCtrl+Shift+H",
            Self::Quit => "CmdOrCtrl+Q",
            Self::Undo => "CmdOrCtrl+Z",
            // Ctrl+Y, as Animate and Windows have it; Ctrl+Shift+Z also redoes (`chords.rs`).
            Self::Redo => "CmdOrCtrl+Y",
            Self::Duplicate => "CmdOrCtrl+D",
            Self::ConvertToSymbol => "F8",
            Self::EditSymbol => "CmdOrCtrl+E",
            Self::ExitSymbol => "CmdOrCtrl+Shift+E",
            Self::FindReplace => "CmdOrCtrl+F",
            Self::CopyFrames => "CmdOrCtrl+Alt+C",
            Self::PasteFrames => "CmdOrCtrl+Alt+V",
            Self::CutFrames => "CmdOrCtrl+Alt+X",
            // Animate's keys for Edit > Select All and Deselect All.
            Self::SelectAll => "CmdOrCtrl+A",
            Self::DeselectAll => "CmdOrCtrl+Shift+A",
            Self::SelectAllFrames => "CmdOrCtrl+Alt+A",
            Self::InsertFrame => "F5",
            Self::RemoveFrame => "Shift+F5",
            Self::InsertKeyframe => "F6",
            Self::ClearKeyframe => "Shift+F6",
            Self::InsertBlankKeyframe => "F7",
            Self::TestMovie => "CmdOrCtrl+Enter",
            // The stage's zoom, as in Animate. The window's own zoom is off in the workspace, so
            // these keys never scale the whole interface.
            Self::ZoomIn => "CmdOrCtrl+=",
            Self::ZoomOut => "CmdOrCtrl+-",
            // Animate 2024's key for Edit Multiple Frames, which left the timeline's toolbar.
            Self::ToggleEditMultipleFrames => "Alt+Shift+E",
            // Animate's key for View > Pasteboard.
            Self::TogglePasteboard => "CmdOrCtrl+Shift+W",
            // Animate's key for View > Grid > Show Grid (issue #213).
            Self::ToggleGrid => "CmdOrCtrl+Alt+G",
            Self::Preferences => "CmdOrCtrl+,",
            // Animate's keys for Window > Timeline and Window > Output.
            Self::ShowTimeline => "CmdOrCtrl+Alt+T",
            Self::ShowOutput => "F2",
            Self::CommandPalette => "CmdOrCtrl+Shift+P",
            // Animate's keys for Modify > Transform > Remove Transform and Create Classic Tween
            // in the studio's own set. Redo stays on Ctrl+Y.
            Self::RemoveTransform => "CmdOrCtrl+Shift+Z",
            Self::ToggleMotionTween => "F1",
            // The studio's key for cutting a sound where the playhead is.
            Self::SplitSound => "F3",
            _ => return None,
        })
    }

    /// The shortcut as a person reads it on this platform: `Ctrl+O`, or `\u{2318}O` on macOS.
    pub fn shortcut_text(self) -> Option<String> {
        let shortcut = self.shortcut()?;
        Some(
            shortcut
                .replace(
                    "CmdOrCtrl+",
                    if cfg!(target_os = "macos") {
                        "\u{2318}"
                    } else {
                        "Ctrl+"
                    },
                )
                .replace(
                    "Shift+",
                    if cfg!(target_os = "macos") {
                        "\u{21e7}"
                    } else {
                        "Shift+"
                    },
                )
                .replace(
                    "Alt+",
                    if cfg!(target_os = "macos") {
                        "\u{2325}"
                    } else {
                        "Alt+"
                    },
                ),
        )
    }

    /// The key that picks this tool when nothing is being typed.
    pub fn tool_key(self) -> Option<&'static str> {
        Some(match self {
            Self::ToolSelect => "V",
            Self::ToolSubselection => "A",
            Self::ToolFreeTransform => "Q",
            Self::ToolPen => "P",
            Self::ToolText => "T",
            Self::ToolHand => "H",
            Self::ToolRotateView => "D",
            Self::ToolZoom => "Z",
            Self::ToolEyedropper => "I",
            // W, as the studio has it; K and S went to other commands.
            Self::ToolBucket => "W",
            Self::ToolEraser => "E",
            Self::ToolPolyStar => "G",
            Self::ToolLasso => "L",
            Self::ToolPencil => "Y",
            Self::ToolBrush => "B",
            Self::ToolRuler => "M",
            Self::ToolGradientTransform => "F",
            Self::ToolLine => "N",
            Self::ToolRectangle => "R",
            Self::ToolEllipse => "O",
            // Width has no letter in Animate; C is free in every set here.
            Self::ToolWidth => "C",
            // Not a tool, but a tool's own switch, a bare letter as in Animate.
            Self::ToggleObjectDrawing => "J",
            // The color wells' swap button and Modify > Shape > Smooth, on the letters the
            // studio's Animate gives them.
            Self::SwapColors => "X",
            Self::SmoothShape => "S",
            _ => return None,
        })
    }

    /// Whether the action picks a tool, so a bare letter may be its shortcut: every tool with a
    /// letter of its own, and those that have none until a person gives them one (the Magnet's
    /// letters are all taken in one built-in set or another, and Polygon has none in Animate).
    pub fn is_tool(self) -> bool {
        self.tool_key().is_some()
            || matches!(
                self,
                Self::ToolMagnet
                    | Self::ToolPaintBrush
                    | Self::ToolPolygon
                    | Self::ToolAssetWarp
                    | Self::ToolWarp
                    | Self::ToolBendLine
                    | Self::ToolInkBottle
                    | Self::ToolMirror
            )
    }

    /// The icon drawn beside the menu item, if it has one.
    pub fn icon(self) -> Option<&'static str> {
        Some(match self {
            Self::Open => "file-open",
            Self::ImportImage => "bitmap",
            Self::ImportSound => "sound",
            Self::ImportVideo => "film",
            Self::ImportImageSequence => "file-import",
            Self::MovieScripts => "file-open",
            Self::ImportBrushProfiles => "tool-brush",
            Self::ImportToStage | Self::ImportToLibrary => "file-open",
            Self::New => "file-new",
            Self::Close => "close",
            Self::Revert => "rotate-ccw",
            Self::SaveAll => "file-save",
            Self::OpenRecent => "file-open",
            Self::PublishSettings => "settings",
            Self::ExportImage => "file-export",
            Self::ExportMovie => "test-movie",
            Self::ExportFla => "file-export",
            Self::ExportSvg | Self::ExportSpriteSheet | Self::ToggleTransparentExport => {
                "file-export"
            }
            Self::Save | Self::SaveAs => "file-save",
            Self::Undo => "undo",
            Self::Redo => "redo",
            Self::Copy => "copy",
            Self::Paste | Self::PasteInPlace => "paste",
            Self::Duplicate => "duplicate",
            Self::Delete => "delete",
            Self::ConvertToSymbol | Self::NewSymbol => "convert-symbol",
            Self::ConvertToBitmap => "bitmap",
            Self::AddInstanceToSymbol => "duplicate",
            Self::IncrementInstances => "frame-insert",
            Self::BakeTransform | Self::RemoveTransform | Self::Distort | Self::Envelope => {
                "tool-transform"
            }
            Self::SmoothShape => "stroke-smooth",
            Self::UnionShapes => "shapes-union",
            // Text only: no icon is drawn for these yet.
            Self::ExpandFill | Self::SoftenFillEdges | Self::ConvertLinesToFills => return None,
            Self::AddShapeHint | Self::RemoveAllShapeHints => return None,
            Self::SwapColors => "swap-colors",
            Self::WorkspaceEssentials
            | Self::WorkspaceAnimator
            | Self::WorkspaceDesigner
            | Self::WorkspaceClassic
            | Self::WorkspaceGame
            | Self::WorkspaceDrawing
            | Self::WorkspaceRigging
            | Self::WorkspaceCompositing
            | Self::WorkspaceSmallScreen => "interface",
            Self::CommandPalette => "search",
            Self::ShowSwatches => "panel-swatches",
            Self::InsertStickFigure | Self::InsertRiggedStickFigure => "stick-figure",
            Self::ShowMannequin
            | Self::ToggleMannequinOnStage
            | Self::PlaceMannequinUnder
            | Self::PlaceMannequinOnLayer
            | Self::ImportMannequinModel
            | Self::NextMannequinModel => "panel-mannequin",
            Self::ShowEffects => "panel-effects",
            Self::ShowShaders => "panel-shaders",
            Self::ShowRigs => "panel-rigs",
            Self::ShowStopMotion => "panel-stop-motion",
            Self::ShowGame => "panel-game",
            Self::ShowGameHierarchy => "panel-game-hierarchy",
            Self::ShowGameAssets => "panel-game-assets",
            Self::ShowGameInspector => "panel-game-inspector",
            Self::ShowGameEvents => "panel-game-events",
            Self::ShowLayerDepth => "panel-layer-depth",
            Self::ShowMovieExplorer => "panel-explorer",
            Self::EditSymbol | Self::ExitSymbol => "symbol-graphic",
            Self::FindReplace => "panel-find",
            Self::ToolSelect => "tool-selection",
            Self::ToolSubselection => "tool-subselection",
            Self::ToolFreeTransform => "tool-transform",
            Self::Group => "group",
            Self::BringToFront | Self::BringForward => "bring-front",
            Self::SendBackward | Self::SendToBack => "send-back",
            Self::Ungroup => "ungroup",
            Self::BreakApart => "break-apart",
            Self::CombineUnion
            | Self::CombineIntersect
            | Self::CombinePunch
            | Self::CombineCrop => {
                return None;
            }
            Self::Publish => "publish",
            Self::DocumentSettings => "settings",
            Self::Preferences => "gear",
            Self::ToolRectangle => "tool-rectangle",
            Self::ToolEllipse => "tool-oval",
            Self::ToolLine => "tool-line",
            Self::ToolPen => "tool-pen",
            Self::ToolText
            | Self::TextBold
            | Self::TextItalic
            | Self::TextLarger
            | Self::TextSmaller => "tool-text",
            Self::ToolHand => "tool-hand",
            Self::ToolRotateView => "tool-rotate-view",
            Self::ToolZoom => "tool-zoom",
            Self::ToolEyedropper => "tool-eyedropper",
            Self::ToolBucket => "tool-bucket",
            Self::ToolInkBottle => "tool-ink-bottle",
            Self::ToolEraser => "tool-eraser",
            Self::ToolPolyStar => "tool-polystar",
            Self::ToolPolygon => "tool-polygon",
            Self::ToolLasso => "tool-lasso",
            Self::ToolPencil => "tool-pencil",
            Self::ToolPaintBrush => "tool-paint-brush",
            Self::ToolBrush => "tool-brush",
            Self::ToolRuler => "tool-ruler",
            Self::ToolMagnet => "tool-magnet",
            Self::ToolAssetWarp => "tool-asset-warp",
            Self::ToolWidth => "tool-width",
            Self::ToolGradientTransform => "tool-gradient-transform",
            Self::ToolWarp => "tool-warp-grid",
            Self::ToolBendLine => "tool-bend-line",
            Self::ToolMirror | Self::MirrorCopyHorizontal | Self::MirrorCopyVertical => {
                "tool-mirror"
            }
            Self::InsertFrame => "frame-insert",
            Self::RemoveFrame => "frame-remove",
            Self::CopyFrames => "copy",
            Self::PasteFrames => "paste",
            Self::CutFrames => "cut",
            Self::SelectAllFrames => "select-all",
            Self::ReverseFrames => "frame-reverse",
            Self::FreezeEffects => "freeze",
            Self::UnfreezeEffects => "unfreeze",
            Self::SplitSound => "cut",
            Self::InsertKeyframe | Self::ConvertToKeyframes => "frame-keyframe",
            Self::InsertBlankKeyframe => "frame-blank-keyframe",
            Self::ClearKeyframe => "frame-blank-keyframe",
            Self::ToggleMotionTween | Self::ToggleShapeTween => "frame-tween",
            Self::PlayPause => "transport-play",
            Self::TestMovie => "test-movie",
            Self::ToggleLayerVisible => "eye",
            Self::ToggleLayerLocked => "lock",
            Self::ToggleLayerMask => "layer-mask",
            Self::ToggleLayerGuide => "layer-motion-guide",
            Self::NewLayer => "layer-new",
            Self::NewRasterLayer => "layer-raster",
            Self::NewLayerFolder => "layer-folder",
            Self::MoveLayerUp => "chevron-up",
            Self::MoveLayerDown => "chevron-down",
            Self::DeleteLayer => "layer-delete",
            Self::ZoomIn => "zoom-in",
            Self::ZoomOut => "zoom-out",
            Self::ZoomFit => "zoom-fit",
            Self::ToggleOnionSkin => "onion-skin",
            Self::ToggleEditMultipleFrames => "edit-multiple-frames",
            Self::ToggleOutlineMode => "outline-square",
            Self::TogglePasteboard => "pasteboard",
            Self::ToggleRulers => "ruler",
            Self::ToggleGuides | Self::ClearGuides => "ruler",
            Self::ToggleGrid => "grid",
            Self::ToggleSnap
            | Self::ToggleSnapAlign
            | Self::ToggleSnapAlignEdges
            | Self::ToggleSnapAlignCenters
            | Self::SnapAlignClose
            | Self::SnapAlignNormal
            | Self::SnapAlignDistant => "snap",
            Self::ToggleLoop => "transport-loop",
            Self::ToggleMute => "sound-mute",
            Self::FlipHorizontal => "flip-horizontal",
            Self::FlipVertical => "flip-vertical",
            Self::RotateClockwise => "rotate-cw",
            Self::RotateCounterclockwise => "rotate-ccw",
            Self::ScaleUp => "zoom-in",
            Self::ScaleDown => "zoom-out",
            Self::ResetLayout => "panel-tools",
            Self::ShowProperties => "panel-properties",
            Self::ShowLibrary => "panel-library",
            Self::ShowColor => "panel-color",
            Self::ShowAlign => "panel-align",
            Self::ShowTransform => "panel-transform",
            Self::ShowHistory => "panel-history",
            Self::ShowTimeline => "panel-timeline",
            Self::ShowOutput => "panel-tools",
            Self::ShowInfo => "panel-properties",
            Self::ShowHome => "home",
            Self::Learn => "help",
            Self::Cut => "cut",
            Self::SelectAll => "select-all",
            Self::Rewind => "transport-first",
            Self::GoToEnd => "transport-last",
            Self::StepForward => "transport-next",
            Self::StepBackward => "transport-prev",
            Self::ActualSize => "zoom-actual",
            Self::DeselectAll => return None,
            Self::About | Self::KeyboardShortcuts => return None,
            Self::Quit => return None,
            Self::ToggleObjectDrawing => return None,
        })
    }
}
