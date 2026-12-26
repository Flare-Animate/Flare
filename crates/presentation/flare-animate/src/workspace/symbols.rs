//! In-place symbol editing and the library.

use flare_commands::Command;
use flare_core::{InstanceId, SymbolId};
use flare_document::Content;
use flare_history::EditorSession;
use flare_tools::ops::{self};
use glamx::DVec2;

use super::*;

/// What the library panel keeps between frames.
pub(super) struct LibraryState {
    pub(super) selected: Option<SymbolId>,
    /// What the next symbol made from a selection, or added to the library, is.
    pub(super) new_kind: flare_document::SymbolKind,
    /// Where on its artwork the next symbol converted with the dialog has its origin.
    pub(super) registration: flare_tools::library::Registration,
    pub(super) search: String,
    /// The symbol being renamed and the text so far.
    pub(super) renaming: Option<(SymbolId, String)>,
    /// The picture of the selected symbol: which symbol, at which revision of the project, and
    /// the texture.
    pub(super) preview: Option<(SymbolId, u64, egui::TextureHandle)>,
    /// What the Library lists: everything, the symbols only, or the imported pictures, videos
    /// and sounds only.
    pub(super) section: LibrarySection,
    /// The picture or video chosen in the Media section.
    pub(super) selected_media: Option<flare_editor::media::AssetId>,
    /// The chosen asset's picture, made once per asset.
    pub(super) media_preview: Option<(flare_editor::media::AssetId, [u8; 32], egui::TextureHandle)>,
    /// The library's folders shown open, by path.
    pub(super) open_folders: std::collections::HashSet<String>,
    /// Folders made here that nothing is in yet; a folder with a symbol in it is in its name.
    pub(super) made_folders: Vec<String>,
    /// The folder last clicked, where a new folder goes.
    pub(super) selected_folder: Option<String>,
    /// The folder being renamed, by path, and the text so far.
    pub(super) renaming_folder: Option<(String, String)>,
}

/// The parts of the Library panel.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum LibrarySection {
    #[default]
    All,
    Symbols,
    Media,
}

impl Default for LibraryState {
    fn default() -> Self {
        Self {
            selected: None,
            new_kind: flare_document::SymbolKind::Graphic,
            registration: flare_tools::library::Registration::default(),
            search: String::new(),
            renaming: None,
            preview: None,
            section: LibrarySection::default(),
            selected_media: None,
            media_preview: None,
            open_folders: std::collections::HashSet::new(),
            made_folders: Vec::new(),
            selected_folder: None,
            renaming_folder: None,
        }
    }
}

impl Workspace {
    // ---- in-place symbol editing -----------------------------------------------------

    /// What a kind of symbol is called in the language being spoken.
    pub(crate) fn kind_label(&self, kind: flare_document::SymbolKind) -> String {
        self.tr(match kind {
            flare_document::SymbolKind::Graphic => "lib-kind-graphic",
            flare_document::SymbolKind::MovieClip => "lib-kind-movie-clip",
            flare_document::SymbolKind::Button => "lib-kind-button",
        })
    }

    pub fn in_symbol(&self) -> bool {
        !self.contexts.is_empty()
    }

    /// Names from the scene down to the symbol being edited, for a breadcrumb.
    pub fn breadcrumb(&self) -> Vec<String> {
        let scene = self
            .session
            .document()
            .scenes()
            .first()
            .map(|s| s.name().to_owned());
        scene
            .into_iter()
            .chain(self.contexts.iter().map(|c| c.name.clone()))
            .collect()
    }

    pub(super) fn reset_view(&mut self) {
        self.cancel_drag();
        self.selected = None;
        self.also_selected.clear();
        self.current_layer = None;
        self.frame = 0;
        self.texture = None;
        self.frame_cache.clear();
        self.context_serial += 1;
    }

    /// Starts editing a symbol's own timeline on its own, its origin at the stage's corner, as
    /// the Library and Edit Symbols open it. Returns whether it started.
    pub fn enter_symbol(&mut self, symbol: SymbolId) -> bool {
        self.open_symbol(symbol, None)
    }

    /// Starts editing the symbol of an instance in place: its artwork stays where the instance
    /// shows it and the rest of the frame shows faded underneath, as a double-click in Animate
    /// does. An instance that cannot be placed (scaled to nothing) opens on its own.
    pub fn enter_instance_in_place(&mut self, instance: InstanceId, symbol: SymbolId) -> bool {
        let place = self.place_instance(instance);
        self.open_symbol(symbol, place)
    }

    fn open_symbol(&mut self, symbol: SymbolId, place: Option<super::in_place::InPlace>) -> bool {
        let Some((scratch, _)) = flare_editor::symbol_workspace(self.document(), symbol) else {
            self.report(tr!(self, "lib-gone"));
            return false;
        };
        let name = self
            .document()
            .symbol(symbol)
            .map_or_else(String::new, |s| s.name().to_owned());
        self.contexts.push(Context {
            symbol,
            name,
            session: EditorSession::new(scratch),
            place,
            parent_frame: self.frame,
        });
        self.reset_view();
        self.status = None;
        true
    }

    /// The symbol behind the selected instance, if an instance is selected.
    pub(super) fn selected_instance_symbol(&self) -> Option<SymbolId> {
        self.selected_instance().map(|(_, symbol)| symbol)
    }

    /// The selected instance and its symbol, if an instance is selected.
    pub(super) fn selected_instance(&self) -> Option<(InstanceId, SymbolId)> {
        let (selected, scene) = (self.selected?, self.scene_id()?);
        match ops::find_element(self.document(), scene, selected)? {
            Content::Instance(instance) => Some((instance.id(), instance.symbol())),
            _ => None,
        }
    }

    pub fn can_edit_selected_symbol(&self) -> bool {
        self.selected_instance_symbol().is_some()
    }

    /// Edit Symbol on a selected instance: the symbol is edited in place, where the instance has
    /// it on the stage, with the rest of the frame faded around it, as a double-click does.
    pub fn edit_selected_symbol(&mut self) {
        match self.selected_instance() {
            Some((instance, symbol)) => {
                self.enter_instance_in_place(instance, symbol);
            }
            None => self.report(tr!(self, "lib-select-instance")),
        }
    }

    /// Leaves the innermost symbol, applying its edits to the parent as one undo step.
    /// Symbols created inside it (Convert to Symbol) join the library in the same step.
    /// If the parent rejects the result (for example a symbol that contains itself) the
    /// edit stays open and the reason is shown.
    pub fn exit_symbol(&mut self) -> bool {
        let Some(context) = self.contexts.pop() else {
            return false;
        };
        let inner = context.session.document();
        let timeline = inner
            .scenes()
            .first()
            .map(|s| s.timeline().clone())
            .unwrap_or_default();
        let parent = self.active().document();
        let new_symbols: Vec<flare_document::Symbol> = inner
            .symbols()
            .iter()
            .filter(|s| parent.symbol(s.id()).is_none())
            .cloned()
            .collect();
        // Sounds imported inside the symbol join the project's library in the same step.
        let mut commands: Vec<Command> = inner
            .sounds()
            .iter()
            .filter(|s| parent.sound(s.id()).is_none())
            .cloned()
            .map(Command::AddSound)
            .collect();
        let changed = parent
            .symbol(context.symbol)
            .is_none_or(|s| s.timeline() != &timeline);
        if changed || !new_symbols.is_empty() || !commands.is_empty() {
            commands.push(Command::MergeSymbolEdit {
                symbol: context.symbol,
                timeline,
                new_symbols,
            });
            if let Err(error) = self.active_mut().apply_labeled(commands, "Edit symbol") {
                self.contexts.push(context);
                self.report(tr!(
                    self,
                    "lib-cannot-leave",
                    &[("error", &error.to_string())]
                ));
                return false;
            }
        }
        self.reset_view();
        // Back in the parent, the playhead is where it was when the symbol was opened.
        self.frame = context.parent_frame;
        self.status = None;
        true
    }

    /// Leaves symbols until only `depth` remain (0 = back to the scene).
    pub fn exit_to_depth(&mut self, depth: usize) -> bool {
        while self.contexts.len() > depth {
            if !self.exit_symbol() {
                return false;
            }
        }
        true
    }

    pub(super) fn exit_all_symbols(&mut self) -> bool {
        self.exit_to_depth(0)
    }

    /// Adds an empty symbol of the remembered type, with the first free name, to the library and
    /// selects it, without asking (Insert > New Symbol asks first, in `symbol_dialog`). Library
    /// edits belong to the main document, so they wait until symbol editing is left.
    pub fn new_symbol(&mut self) {
        if self.in_symbol() {
            self.report(tr!(self, "lib-leave-editing"));
            return;
        }
        let name = flare_tools::library::free_symbol_name(self.document(), |n| {
            tr!(self, "lib-symbol-name", &[("n", &n.to_string())])
        });
        match flare_tools::library::create_symbol(self.document(), &name, self.library.new_kind) {
            Ok((commands, id)) => {
                self.run_batch(commands, "add the symbol");
                if self.status.is_none() {
                    self.library.selected = Some(id);
                }
            }
            Err(error) => self.report(error.to_string()),
        }
    }

    /// Makes a library symbol another kind, as one undo step.
    pub fn set_symbol_kind(&mut self, id: SymbolId, kind: flare_document::SymbolKind) {
        if self.in_symbol() {
            self.report(tr!(self, "lib-leave-editing"));
            return;
        }
        if self.document().symbol(id).is_none_or(|s| s.kind() == kind) {
            return;
        }
        self.run_batch(
            vec![Command::SetSymbolKind { symbol: id, kind }],
            "change the symbol's type",
        );
    }

    /// Renames a library symbol; a blank name is ignored.
    pub fn rename_symbol(&mut self, id: SymbolId, name: &str) {
        let name = name.trim();
        if name.is_empty() || self.in_symbol() {
            return;
        }
        if self.document().symbol(id).is_some_and(|s| s.name() == name) {
            return;
        }
        let command = Command::RenameSymbol {
            symbol: id,
            name: name.to_owned(),
        };
        self.run_batch(vec![command], "rename the symbol");
    }

    /// Deletes a library symbol; the edit is refused while an instance still uses it.
    pub fn delete_symbol(&mut self, id: SymbolId) {
        if self.in_symbol() {
            self.report(tr!(self, "lib-leave-editing"));
            return;
        }
        self.run_batch(vec![Command::RemoveSymbol(id)], "delete the symbol");
        if self.library.selected == Some(id) {
            self.library.selected = None;
        }
    }

    /// Places an instance of `symbol` with its middle at `at` on the active layer's keyframe at
    /// the playhead (a new keyframe there if the frame only holds an earlier one), selected, as
    /// one undo step: a symbol dragged from the Library and let go on the stage.
    pub fn place_symbol_at(&mut self, symbol: SymbolId, at: Pos2) {
        let Some(scene) = self.scene_id() else {
            return;
        };
        if self.contexts.iter().any(|c| c.symbol == symbol) {
            self.report(tr!(self, "lib-contain-itself"));
            return;
        }
        let middle = ops::symbol_bounds(self.document(), symbol).map_or(DVec2::ZERO, |b| {
            DVec2::new(f64::from(b.center().x), f64::from(b.center().y))
        });
        let to = DVec2::new(f64::from(at.x), f64::from(at.y)) - middle;
        let Ok(transform) = flare_core::Transform2D::new(glamx::DAffine2::from_translation(to))
        else {
            return;
        };
        let instance = flare_document::Instance::new(InstanceId::new(), symbol, transform);
        let new_layer = tr!(self, "name-new-layer", &[("n", "1")]);
        let plan = flare_tools::drawing::place_contents(
            self.document(),
            scene,
            self.drawing_target(),
            self.frame,
            None,
            vec![Content::Instance(instance)],
            &new_layer,
        );
        match plan {
            Ok(plan) => {
                self.run_batch(plan.commands, "place instance");
                if self.status.is_none() {
                    self.current_layer = Some(plan.layer);
                    self.selected = plan.placed.first().copied();
                    self.also_selected.clear();
                    self.validate_selection();
                }
            }
            Err(refusal) => {
                let message = self.drawing_refusal(&refusal);
                self.report(message);
            }
        }
    }

    pub fn place_selected_symbol(&mut self) {
        let (Some(symbol), Some(scene)) = (self.library.selected, self.scene_id()) else {
            self.report(tr!(self, "lib-select-first"));
            return;
        };
        if self.contexts.iter().any(|c| c.symbol == symbol) {
            self.report(tr!(self, "lib-contain-itself"));
            return;
        }
        let stage = self.document().stage();
        let center = DVec2::new(
            f64::from(stage.width()) / 2.0,
            f64::from(stage.height()) / 2.0,
        );
        if let Some(commands) = ops::place_instance(self.document(), scene, symbol, center) {
            self.run_batch(commands, "place instance");
        }
    }
}
