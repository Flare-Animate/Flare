//! The menu bar's structure, shared by the in-window menu and the native one.

use super::MenuAction;

/// One entry in a menu: an action or a separator line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuEntry {
    Action(MenuAction),
    Separator,
    /// A command that is planned but does not exist yet: shown dimmed, does nothing.
    Mock(&'static str),
    /// A menu inside the menu, as Animate's Import, Export, Transform and Timeline are.
    Submenu(&'static str, &'static [MenuEntry]),
}

use MenuAction as A;
use MenuEntry::{Action, Mock, Separator, Submenu};

/// The menu structure, shared by every menu surface: (title, entries).
///
/// The titles and where commands sit follow Animate's menu bar (File, Edit, View, Insert, Modify,
/// Text, Commands, Control, Window, Help; Debug is for ActionScript and is left out), so a person
/// who knows Animate finds things where they expect them. `Mock` entries are commands that are
/// planned but do not exist yet. They are shown dimmed so the menus already have their final shape;
/// each becomes an `Action` when its feature lands.
pub const MENU_LAYOUT: &[(&str, &[MenuEntry])] = &[
    (
        "File",
        &[
            Action(A::New),
            Action(A::Open),
            Action(A::OpenRecent),
            Action(A::Close),
            Separator,
            Action(A::Save),
            Action(A::SaveAs),
            Action(A::SaveAll),
            Action(A::Revert),
            Separator,
            Submenu(
                "Import",
                &[
                    Action(A::ImportToStage),
                    Action(A::ImportToLibrary),
                    Separator,
                    Action(A::ImportImage),
                    Action(A::ImportSound),
                    Action(A::ImportVideo),
                    Action(A::ImportImageSequence),
                    Action(A::ImportBrushProfiles),
                ],
            ),
            Submenu(
                "Export",
                &[
                    Action(A::ExportImage),
                    Action(A::ExportMovie),
                    Action(A::ExportFla),
                    Action(A::ExportSvg),
                    Action(A::ExportSpriteSheet),
                    Separator,
                    Action(A::ToggleTransparentExport),
                ],
            ),
            Separator,
            Action(A::PublishSettings),
            Action(A::Publish),
            Separator,
            Action(A::Quit),
        ],
    ),
    (
        "Edit",
        &[
            Action(A::Undo),
            Action(A::Redo),
            Separator,
            Action(A::Cut),
            Action(A::Copy),
            Action(A::Paste),
            Action(A::PasteInPlace),
            Action(A::Duplicate),
            Action(A::Delete),
            Separator,
            Action(A::SelectAll),
            Action(A::DeselectAll),
            Separator,
            Submenu(
                "Timeline",
                &[
                    Action(A::RemoveFrame),
                    Separator,
                    Action(A::CutFrames),
                    Action(A::CopyFrames),
                    Action(A::PasteFrames),
                    Separator,
                    Action(A::SelectAllFrames),
                ],
            ),
            Separator,
            Action(A::EditSymbol),
            Action(A::ExitSymbol),
            Separator,
            Action(A::FindReplace),
            Separator,
            Action(A::Preferences),
            Action(A::KeyboardShortcuts),
        ],
    ),
    (
        "View",
        &[
            Action(A::ZoomIn),
            Action(A::ZoomOut),
            Action(A::ZoomFit),
            Action(A::ActualSize),
            Separator,
            Action(A::ToggleRulers),
            Action(A::ToggleGrid),
            Action(A::ToggleGuides),
            Action(A::ClearGuides),
            Submenu(
                "Snapping",
                &[
                    Action(A::ToggleSnap),
                    Separator,
                    Action(A::ToggleSnapAlign),
                    Action(A::ToggleSnapAlignEdges),
                    Action(A::ToggleSnapAlignCenters),
                    Separator,
                    Action(A::SnapAlignClose),
                    Action(A::SnapAlignNormal),
                    Action(A::SnapAlignDistant),
                ],
            ),
            Separator,
            Action(A::ToggleOnionSkin),
            Action(A::ToggleEditMultipleFrames),
            Action(A::ToggleOutlineMode),
            Action(A::TogglePasteboard),
            Separator,
            Submenu(
                "Mannequin",
                &[
                    Action(A::ToggleMannequinOnStage),
                    Action(A::PlaceMannequinUnder),
                    Action(A::PlaceMannequinOnLayer),
                    Separator,
                    Action(A::ImportMannequinModel),
                    Action(A::NextMannequinModel),
                ],
            ),
            Separator,
            Action(A::ResetLayout),
        ],
    ),
    (
        "Insert",
        &[
            Action(A::NewSymbol),
            Action(A::InsertStickFigure),
            Action(A::InsertRiggedStickFigure),
            Separator,
            Submenu(
                "Timeline",
                &[
                    Action(A::NewLayer),
                    Action(A::NewRasterLayer),
                    Action(A::NewLayerFolder),
                    Action(A::InsertFrame),
                    Action(A::InsertKeyframe),
                    Action(A::InsertBlankKeyframe),
                ],
            ),
            Separator,
            Action(A::ToggleMotionTween),
            Action(A::ToggleShapeTween),
            Separator,
            Mock("Scene"),
        ],
    ),
    (
        "Modify",
        &[
            Action(A::DocumentSettings),
            Separator,
            Action(A::ConvertToSymbol),
            Action(A::ConvertToBitmap),
            Action(A::BreakApart),
            Submenu(
                "Combine Objects",
                &[
                    Action(A::CombineUnion),
                    Action(A::CombineIntersect),
                    Action(A::CombinePunch),
                    Action(A::CombineCrop),
                ],
            ),
            Separator,
            Submenu(
                "Shape",
                &[
                    Action(A::SmoothShape),
                    Action(A::UnionShapes),
                    Action(A::ExpandFill),
                    Action(A::SoftenFillEdges),
                    Action(A::ConvertLinesToFills),
                    Action(A::AddShapeHint),
                    Action(A::RemoveAllShapeHints),
                ],
            ),
            Submenu(
                "Timeline",
                &[
                    Action(A::ToggleLayerVisible),
                    Action(A::ToggleLayerLocked),
                    Action(A::ToggleLayerMask),
                    Action(A::ToggleLayerGuide),
                    Separator,
                    Action(A::MoveLayerUp),
                    Action(A::MoveLayerDown),
                    Action(A::DeleteLayer),
                    Separator,
                    Action(A::ClearKeyframe),
                    Action(A::ConvertToKeyframes),
                    Action(A::ReverseFrames),
                    Separator,
                    Action(A::FreezeEffects),
                    Action(A::UnfreezeEffects),
                    Separator,
                    Action(A::SplitSound),
                ],
            ),
            Submenu(
                "Transform",
                &[
                    Action(A::FlipHorizontal),
                    Action(A::FlipVertical),
                    Separator,
                    Action(A::RotateClockwise),
                    Action(A::RotateCounterclockwise),
                    Action(A::ScaleUp),
                    Action(A::ScaleDown),
                    Action(A::RemoveTransform),
                    Separator,
                    Action(A::Distort),
                    Action(A::Envelope),
                    Separator,
                    Action(A::MirrorCopyHorizontal),
                    Action(A::MirrorCopyVertical),
                ],
            ),
            Submenu(
                "Arrange",
                &[
                    Action(A::BringToFront),
                    Action(A::BringForward),
                    Action(A::SendBackward),
                    Action(A::SendToBack),
                ],
            ),
            Mock("Align"),
            Separator,
            Action(A::Group),
            Action(A::Ungroup),
        ],
    ),
    (
        "Text",
        &[
            Action(A::TextBold),
            Action(A::TextItalic),
            Separator,
            Action(A::TextLarger),
            Action(A::TextSmaller),
            Separator,
            Mock("Font..."),
            Mock("Align"),
            Mock("Check Spelling"),
        ],
    ),
    (
        "Commands",
        &[
            Action(A::CommandPalette),
            Mock("Manage Saved Commands..."),
            Mock("Get More Commands..."),
            Separator,
            // The library commands of Animate's own toolbar scripts (issue #11).
            Action(A::IncrementInstances),
            Action(A::AddInstanceToSymbol),
            Action(A::BakeTransform),
        ],
    ),
    (
        "Control",
        &[
            Action(A::PlayPause),
            Action(A::Rewind),
            Action(A::GoToEnd),
            Action(A::StepForward),
            Action(A::StepBackward),
            Separator,
            Action(A::TestMovie),
            Separator,
            Action(A::ToggleLoop),
            Action(A::ToggleMute),
        ],
    ),
    (
        "Debug",
        &[
            Mock("Debug Movie"),
            Separator,
            Mock("Continue"),
            Mock("End Debug Session"),
            Separator,
            Mock("Step Over"),
            Mock("Step In"),
            Mock("Step Out"),
            Separator,
            Mock("Remove All Breakpoints"),
            Separator,
            Action(A::MovieScripts),
        ],
    ),
    (
        "Window",
        &[
            Action(A::ShowTimeline),
            Action(A::ShowProperties),
            Action(A::ShowLibrary),
            Action(A::ShowColor),
            Action(A::ShowSwatches),
            Action(A::ShowAlign),
            Action(A::ShowTransform),
            Action(A::ShowHistory),
            Action(A::ShowInfo),
            Action(A::ShowMannequin),
            Action(A::ShowEffects),
            Action(A::ShowShaders),
            Action(A::ShowRigs),
            Action(A::ShowStopMotion),
            Submenu(
                "Game",
                &[
                    Action(A::ShowGame),
                    Action(A::ShowGameHierarchy),
                    Action(A::ShowGameAssets),
                    Action(A::ShowGameInspector),
                    Action(A::ShowGameEvents),
                ],
            ),
            Action(A::ShowLayerDepth),
            Action(A::ShowMovieExplorer),
            Action(A::ShowOutput),
            Separator,
            Submenu(
                "Workspaces",
                &[
                    Action(A::WorkspaceEssentials),
                    Action(A::WorkspaceAnimator),
                    Action(A::WorkspaceDesigner),
                    Action(A::WorkspaceClassic),
                    Action(A::WorkspaceGame),
                    Action(A::WorkspaceDrawing),
                    Action(A::WorkspaceRigging),
                    Action(A::WorkspaceCompositing),
                    Action(A::WorkspaceSmallScreen),
                ],
            ),
        ],
    ),
    ("Help", &[Action(A::Learn), Separator, Action(A::About)]),
];

/// The commands that have no menu item, because Animate has none for them either: the tools are
/// picked from the tool strip or by their keys, and Home is the house in the top bar.
pub const OFF_MENU: &[MenuAction] = &[
    A::ToolSelect,
    A::ToolSubselection,
    A::ToolFreeTransform,
    A::ToolRectangle,
    A::ToolEllipse,
    A::ToolLine,
    A::ToolPen,
    A::ToolText,
    A::ToolHand,
    A::ToolRotateView,
    A::ToolZoom,
    A::ToolEyedropper,
    A::ToolBucket,
    A::ToolInkBottle,
    A::ToolEraser,
    A::ToolPolyStar,
    A::ToolPolygon,
    A::ToolLasso,
    A::ToolPencil,
    A::ToolPaintBrush,
    A::ToolBrush,
    A::ToolRuler,
    A::ToolMirror,
    A::ToolMagnet,
    A::ToolAssetWarp,
    A::ToolWidth,
    A::ToolGradientTransform,
    A::ToolWarp,
    A::ToolBendLine,
    // A switch in the drawing tools' options, as in Animate, with its letter.
    A::ToggleObjectDrawing,
    A::SwapColors,
    A::ShowHome,
];

/// Every entry of every menu, submenus opened, in order.
pub fn all_entries() -> Vec<MenuEntry> {
    fn walk(entries: &[MenuEntry], out: &mut Vec<MenuEntry>) {
        for entry in entries {
            out.push(*entry);
            if let MenuEntry::Submenu(_, inner) = entry {
                walk(inner, out);
            }
        }
    }
    let mut out = Vec::new();
    for (_, entries) in MENU_LAYOUT {
        walk(entries, &mut out);
    }
    out
}
