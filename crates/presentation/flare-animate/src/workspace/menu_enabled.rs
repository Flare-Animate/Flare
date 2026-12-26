//! Which menu actions apply right now: a menu item is greyed out when its action cannot run.

use flare_menubar::MenuAction;

use super::*;

impl Workspace {
    /// Whether `action` can run right now (menu items are greyed out when it cannot).
    pub fn is_enabled(&self, action: MenuAction) -> bool {
        let layer = self.active_layer();
        // A lock keeps the stage from changing a layer, not the timeline: frames are inserted,
        // moved and cut on a locked layer, as in Animate.
        let editable_layer = layer.is_some();
        let layer_count = self
            .document()
            .scenes()
            .first()
            .map_or(0, |s| s.timeline().layers().len());
        let position = layer.and_then(|l| {
            self.document()
                .scenes()
                .first()?
                .timeline()
                .layers()
                .iter()
                .position(|c| c.id() == l.id())
        });
        // Home hides the document, so only commands that do not act on it are offered.
        if self.windows.home
            && !matches!(
                action,
                MenuAction::Open
                    | MenuAction::New
                    | MenuAction::OpenRecent
                    | MenuAction::Quit
                    | MenuAction::ShowHome
                    | MenuAction::Preferences
                    | MenuAction::About
                    | MenuAction::Learn
                    | MenuAction::KeyboardShortcuts
            )
        {
            return false;
        }
        match action {
            MenuAction::Open | MenuAction::Save | MenuAction::SaveAs | MenuAction::Quit => true,
            MenuAction::ImportSound => true,
            MenuAction::ImportImage => !self.in_symbol(),
            // Brought into the scene's document, so not from inside a symbol; one read at a time.
            MenuAction::ImportToStage => {
                !self.in_symbol() && self.scene_id().is_some() && self.importing_into.is_none()
            }
            MenuAction::ImportToLibrary => !self.in_symbol() && self.importing_into.is_none(),
            MenuAction::ImportBrushProfiles | MenuAction::MovieScripts => true,
            MenuAction::ImportImageSequence => !self.in_symbol(),
            // A browser has no ffmpeg to read a movie with.
            MenuAction::ImportVideo => {
                !cfg!(target_arch = "wasm32")
                    && !self.in_symbol()
                    && self.scene_id().is_some()
                    && !self.video_import_busy()
            }
            MenuAction::NewLayer | MenuAction::NewRasterLayer | MenuAction::NewLayerFolder => {
                !self.document().scenes().is_empty()
            }
            MenuAction::New | MenuAction::Close => !self.in_symbol(),
            MenuAction::SaveAll => self.is_dirty(),
            MenuAction::OpenRecent => !self.home.recent.is_empty(),
            MenuAction::PublishSettings => true,
            MenuAction::Revert => self.path.is_some() && self.is_dirty(),
            MenuAction::ExportImage
            | MenuAction::ExportMovie
            | MenuAction::ExportFla
            | MenuAction::ExportSvg
            | MenuAction::ExportSpriteSheet => !self.document().scenes().is_empty(),
            MenuAction::Undo => self.active().can_undo(),
            MenuAction::Redo => self.active().can_redo(),
            MenuAction::Paste | MenuAction::Copy | MenuAction::Cut => self.clip_key_enabled(action),
            MenuAction::PasteInPlace => !self.clipboard.is_empty(),
            MenuAction::SelectAll => self.scene_id().is_some_and(|scene| {
                !ops::spans_at_frame(self.document(), scene, self.frame).is_empty()
            }),
            MenuAction::PlaceMannequinUnder
            | MenuAction::PlaceMannequinOnLayer
            | MenuAction::InsertStickFigure
            | MenuAction::InsertRiggedStickFigure => !self.document().scenes().is_empty(),
            MenuAction::Rewind | MenuAction::StepBackward => self.frame > 0,
            MenuAction::GoToEnd => self.frame + 1 < self.scene_frames(),
            MenuAction::StepForward | MenuAction::ActualSize => true,
            MenuAction::CopyFrames => editable_layer || self.frame_range.is_some(),
            MenuAction::CutFrames => editable_layer,
            MenuAction::SelectAllFrames => layer.is_some_and(|l| !l.spans().is_empty()),
            MenuAction::ReverseFrames => editable_layer && self.frame_range.is_some(),
            MenuAction::PasteFrames => self.frame_clipboard.is_some() && layer.is_some(),
            // The Magic Wand's picked pixels are a selection too.
            MenuAction::Delete | MenuAction::DeselectAll => {
                self.has_selection() || self.wand_has_pixels()
            }
            MenuAction::Duplicate
            | MenuAction::FlipHorizontal
            | MenuAction::FlipVertical
            | MenuAction::MirrorCopyHorizontal
            | MenuAction::MirrorCopyVertical
            | MenuAction::RotateClockwise
            | MenuAction::RotateCounterclockwise
            | MenuAction::ScaleUp
            | MenuAction::ScaleDown => self.has_selection(),
            MenuAction::ConvertToSymbol => self.can_convert_selection(),
            MenuAction::ConvertToBitmap => self.can_convert_to_bitmap(),
            MenuAction::BringToFront
            | MenuAction::BringForward
            | MenuAction::SendBackward
            | MenuAction::SendToBack => self.has_selection(),
            MenuAction::Group => self.selection_all().len() >= 2,
            MenuAction::Ungroup => self.selection_has_instance(),
            MenuAction::BreakApart => self.selection_can_break_apart(),
            MenuAction::CombineUnion
            | MenuAction::CombineIntersect
            | MenuAction::CombinePunch
            | MenuAction::CombineCrop => self.selection_can_combine(),
            MenuAction::IncrementInstances => self.selected_instance_symbol().is_some(),
            MenuAction::AddInstanceToSymbol => self.in_symbol() && self.has_selection(),
            MenuAction::BakeTransform => self.selection_has_instance(),
            MenuAction::Publish => !self.document().scenes().is_empty(),
            MenuAction::DocumentSettings | MenuAction::Preferences => true,
            MenuAction::EditSymbol => self.can_edit_selected_symbol(),
            MenuAction::ExitSymbol => self.in_symbol(),
            // Library symbols are edited in the main document, not in a symbol's scratch copy.
            MenuAction::FindReplace => !self.in_symbol(),
            MenuAction::ToolSelect
            | MenuAction::ToolSubselection
            | MenuAction::ToolFreeTransform
            | MenuAction::ToolRectangle
            | MenuAction::ToolEllipse
            | MenuAction::ToolLine
            | MenuAction::ToolPen
            | MenuAction::ToolText
            | MenuAction::ToolHand
            | MenuAction::ToolRotateView
            | MenuAction::ToolZoom
            | MenuAction::ToolEyedropper
            | MenuAction::ToolBucket
            | MenuAction::ToolInkBottle
            | MenuAction::ToolEraser
            | MenuAction::ToolPolyStar
            | MenuAction::ToolPolygon
            | MenuAction::ToolLasso
            | MenuAction::ToolPencil
            | MenuAction::ToolPaintBrush
            | MenuAction::ToolBrush
            | MenuAction::ToolRuler
            | MenuAction::ToolMirror
            | MenuAction::ToolMagnet
            | MenuAction::ToolAssetWarp
            | MenuAction::ToolWidth
            | MenuAction::ToolWarp
            | MenuAction::ToolBendLine
            | MenuAction::ToolGradientTransform
            | MenuAction::PlayPause
            | MenuAction::ZoomIn
            | MenuAction::ZoomOut => true,
            MenuAction::ZoomFit => !self.stage_view.is_fit(),
            // Only where the switch is shown: the tools that draw shapes.
            MenuAction::ToggleObjectDrawing => self.tool.has_drawing_mode(),
            MenuAction::InsertFrame
            | MenuAction::RemoveFrame
            | MenuAction::InsertKeyframe
            | MenuAction::InsertBlankKeyframe
            | MenuAction::ClearKeyframe
            | MenuAction::ConvertToKeyframes => editable_layer,
            MenuAction::ToggleMotionTween => self.can_toggle_motion_tween(),
            MenuAction::ToggleShapeTween => self.selection_holds_shape(),
            MenuAction::ToggleLayerVisible
            | MenuAction::ToggleLayerLocked
            | MenuAction::ToggleLayerMask
            | MenuAction::ToggleLayerGuide => layer.is_some(),
            MenuAction::MoveLayerUp => position.is_some_and(|p| p > 0),
            MenuAction::MoveLayerDown => position.is_some_and(|p| p + 1 < layer_count),
            MenuAction::DeleteLayer => layer.is_some() && layer_count > 1,
            MenuAction::ResetLayout
            | MenuAction::WorkspaceEssentials
            | MenuAction::WorkspaceAnimator
            | MenuAction::WorkspaceDesigner
            | MenuAction::WorkspaceClassic
            | MenuAction::WorkspaceGame
            | MenuAction::WorkspaceDrawing
            | MenuAction::WorkspaceRigging
            | MenuAction::WorkspaceCompositing
            | MenuAction::WorkspaceSmallScreen => true,
            MenuAction::TextBold
            | MenuAction::TextItalic
            | MenuAction::TextLarger
            | MenuAction::TextSmaller => true,
            MenuAction::ToggleGuides | MenuAction::ToggleTransparentExport => true,
            MenuAction::ClearGuides => !self.display.guides.is_empty(),
            MenuAction::NewSymbol => !self.in_symbol(),
            MenuAction::About
            | MenuAction::Learn
            | MenuAction::KeyboardShortcuts
            | MenuAction::CommandPalette => true,
            MenuAction::ShowProperties
            | MenuAction::ShowLibrary
            | MenuAction::ShowColor
            | MenuAction::ShowAlign
            | MenuAction::ShowTransform
            | MenuAction::ShowHistory
            | MenuAction::ShowTimeline
            | MenuAction::ShowOutput
            | MenuAction::ShowInfo
            | MenuAction::ShowSwatches
            | MenuAction::ShowMannequin
            | MenuAction::ToggleMannequinOnStage
            | MenuAction::ImportMannequinModel
            | MenuAction::NextMannequinModel
            | MenuAction::ShowEffects
            | MenuAction::ShowShaders
            | MenuAction::ShowRigs
            | MenuAction::ShowStopMotion
            | MenuAction::ShowGame
            | MenuAction::ShowGameHierarchy
            | MenuAction::ShowGameAssets
            | MenuAction::ShowGameInspector
            | MenuAction::ShowGameEvents
            | MenuAction::ShowLayerDepth
            | MenuAction::ShowMovieExplorer
            | MenuAction::ShowHome => true,
            MenuAction::ToggleOnionSkin
            | MenuAction::ToggleEditMultipleFrames
            | MenuAction::ToggleOutlineMode
            | MenuAction::TogglePasteboard
            | MenuAction::ToggleRulers
            | MenuAction::ToggleGrid
            | MenuAction::ToggleSnap
            | MenuAction::ToggleSnapAlign
            | MenuAction::ToggleSnapAlignEdges
            | MenuAction::ToggleSnapAlignCenters
            | MenuAction::SnapAlignClose
            | MenuAction::SnapAlignNormal
            | MenuAction::SnapAlignDistant
            | MenuAction::ToggleLoop
            | MenuAction::ToggleMute => true,
            MenuAction::TestMovie => true,
            MenuAction::FreezeEffects | MenuAction::UnfreezeEffects => self.can_freeze(action),
            MenuAction::SplitSound => self.can_split_sound(),
            MenuAction::RemoveTransform => self.selection_has_transform(),
            MenuAction::Envelope | MenuAction::Distort => self.selection_has_shape(),
            MenuAction::SmoothShape | MenuAction::UnionShapes => self.can_reshape(action),
            MenuAction::ExpandFill
            | MenuAction::SoftenFillEdges
            | MenuAction::ConvertLinesToFills => self.can_grow(),
            MenuAction::AddShapeHint => self.can_add_shape_hint(),
            MenuAction::RemoveAllShapeHints => self.has_shape_hints(),
            MenuAction::SwapColors => true,
        }
    }
}
