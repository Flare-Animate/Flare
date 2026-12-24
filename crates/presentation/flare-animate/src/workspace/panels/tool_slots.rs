//! The tool strip's slots. As in Animate, a slot holds related tools and shows the one in use;
//! pressing and holding it, or right-clicking, opens a list of the rest. Tools Flare has not
//! built are in the lists dimmed, where Animate has them.

use crate::workspace::{Tool, Workspace};
use egui::Ui;
use flare_ui::{chrome, icons, theme};

use super::TOOL_ICON;

/// One tool in a slot, built or not.
pub(crate) struct Variant {
    pub(crate) icon: &'static str,
    pub(crate) name: &'static str,
    /// The key that picks it; empty for a tool that is not built.
    pub(crate) key: &'static str,
    /// The tool itself, or `None` for one that is only a place for it in the list.
    pub(crate) tool: Option<Tool>,
}

/// The message that names a tool, whatever language is spoken. The English `name` stays the
/// tool's identity (what the preferences keep and the lists compare); only the drawn text is
/// looked up.
pub(crate) fn name_key(icon: &str) -> String {
    format!(
        "tools-name-{}",
        icon.split_once('-').map_or(icon, |(_, name)| name)
    )
}

const fn real(icon: &'static str, name: &'static str, key: &'static str, tool: Tool) -> Variant {
    Variant {
        icon,
        name,
        key,
        tool: Some(tool),
    }
}

const fn mock(icon: &'static str, name: &'static str) -> Variant {
    Variant {
        icon,
        name,
        key: "",
        tool: None,
    }
}

/// The tools one cell of the strip stands for.
pub(crate) type Slot = &'static [Variant];

/// How long a press has to last to open a slot's list, in seconds.
const HOLD: f64 = 0.35;

/// The strip's categories, divided by a line, in the order Animate's toolbar has them. Every tool
/// Flare has is in exactly one slot or in [`EXTRA`].
pub(crate) static SLOT_GROUPS: &[&[Slot]] = &[
    &[
        &[
            real("tool-selection", "Selection", "V", Tool::Select),
            real("tool-subselection", "Subselection", "A", Tool::Subselection),
            real("tool-magnet", "Magnet", "", Tool::Magnet),
        ],
        &[
            real("tool-transform", "Free Transform", "Q", Tool::FreeTransform),
            real(
                "tool-gradient-transform",
                "Gradient Transform",
                "F",
                Tool::GradientTransform,
            ),
        ],
        &[
            real("tool-lasso", "Lasso", "L", Tool::Lasso),
            real("tool-lasso-polygon", "Polygon", "", Tool::PolygonLasso),
            real("tool-magic-wand", "Magic Wand", "", Tool::MagicWand),
        ],
    ],
    &[
        &[
            real("tool-pencil", "Pencil", "Y", Tool::Pencil),
            real("tool-paint-brush", "Paint Brush", "", Tool::PaintBrush),
        ],
        &[real("tool-brush", "Brush", "B", Tool::Brush)],
        &[real("tool-eraser", "Eraser", "E", Tool::Eraser)],
        &[
            real("tool-rectangle", "Rectangle", "R", Tool::Rectangle),
            real("tool-oval", "Oval", "O", Tool::Ellipse),
            real(
                "tool-rectangle-primitive",
                "Rectangle Primitive",
                "",
                Tool::RectanglePrimitive,
            ),
            real(
                "tool-oval-primitive",
                "Oval Primitive",
                "",
                Tool::OvalPrimitive,
            ),
            real("tool-polystar", "PolyStar", "G", Tool::PolyStar),
            real("tool-polygon", "Polygon Shape", "", Tool::Polygon),
        ],
        &[real("tool-line", "Line", "N", Tool::Line)],
    ],
    &[
        &[
            real("tool-pen", "Pen", "P", Tool::Pen),
            real("tool-anchor-add", "Add Anchor Point", "=", Tool::AddAnchor),
            real(
                "tool-anchor-delete",
                "Delete Anchor Point",
                "-",
                Tool::DeleteAnchor,
            ),
            real(
                "tool-anchor-convert",
                "Convert Anchor Point",
                "C",
                Tool::ConvertAnchor,
            ),
        ],
        &[real("tool-text", "Text", "T", Tool::Text)],
        &[
            real("tool-bucket", "Paint Bucket", "W", Tool::Bucket),
            real("tool-ink-bottle", "Ink Bottle", "", Tool::InkBottle),
        ],
        &[real("tool-eyedropper", "Eyedropper", "I", Tool::Eyedropper)],
        &[
            real("tool-asset-warp", "Asset Warp", "", Tool::AssetWarp),
            real("tool-warp-grid", "Grid Warp", "", Tool::Warp),
            real("tool-bend-line", "Bend Line", "", Tool::BendLine),
        ],
    ],
    &[
        &[
            real("tool-hand", "Hand", "H", Tool::Hand),
            real("tool-rotate-view", "Rotation", "D", Tool::RotateView),
            mock("tool-time-scrub", "Time scrub"),
        ],
        &[real("tool-zoom", "Zoom", "Z", Tool::Zoom)],
        EXTRA,
    ],
];

/// The "…" cell at the foot of the strip: the tools that are not in
/// the strip itself. Its list holds Flare's own Mirror and Ruler, and the tools Animate has that
/// Flare has not built.
pub(crate) static EXTRA: Slot = &[
    real("tool-mirror", "Mirror", "", Tool::Mirror),
    real("tool-ruler", "Ruler", "M", Tool::Ruler),
    real("tool-smudge", "Smudge", "", Tool::Smudge),
    real("tool-blur", "Blur", "", Tool::Blur),
    mock("tool-3d-rotation", "3D Rotation"),
    mock("tool-3d-translation", "3D Translation"),
    mock("tool-deco", "Deco"),
    real("tool-bone", "Bone", "", Tool::Bone),
    mock("tool-bind", "Bind"),
    real("tool-width", "Width", "", Tool::Width),
    real("tool-camera", "Camera", "", Tool::Camera),
];

/// Whether `slot` is the "…" cell, which shows its dots whatever tool is in hand.
/// Whether a cell is drawn in the strip: the "…" list, and every cell with a tool that works.
/// One whose tools are all still to come would only be a dim button that does nothing.
pub(crate) fn shows_in_strip(slot: Slot) -> bool {
    is_extra(slot) || slot.iter().any(|v| v.tool.is_some())
}

pub(crate) fn is_extra(slot: Slot) -> bool {
    slot.len() == EXTRA.len() && std::ptr::eq(slot.as_ptr(), EXTRA.as_ptr())
}

/// The member of `slot` the cell shows: the tool in hand if the slot has it, else the one last
/// picked from its list, else the first that is built, else the first.
pub(crate) fn front(slot: Slot, current: Tool, picked: Option<usize>) -> &'static Variant {
    let variant = slot
        .iter()
        .find(|v| v.tool == Some(current))
        .or_else(|| {
            picked
                .and_then(|i| slot.get(i))
                .filter(|v| v.tool.is_some())
        })
        .or_else(|| slot.iter().find(|v| v.tool.is_some()))
        .or(slot.first());
    // Slots are written out above and none is empty.
    variant.unwrap_or(&SLOT_GROUPS[0][0][0])
}

impl Workspace {
    /// One cell of the strip. Clicking picks the tool shown; the list opens on a right-click or
    /// a long press. Returns the tool picked, if any.
    pub(crate) fn slot_cell(&mut self, ui: &mut Ui, slot: Slot) -> Option<Tool> {
        let picked = self.slot_choice.get(slot[0].name).copied();
        let shown = front(slot, self.tool, picked);
        let extra = is_extra(slot);
        let active = if extra {
            slot.iter().any(|v| v.tool == Some(self.tool))
        } else {
            shown.tool.is_some_and(|t| t == self.tool)
        };
        // A tool not built gets "(Not available yet)" added by the button itself.
        let hint = if extra {
            tr!(self, "tools-more")
        } else if shown.key.is_empty() {
            self.tr(&name_key(shown.icon))
        } else {
            format!("{} ({})", self.tr(&name_key(shown.icon)), shown.key)
        };
        let response = chrome::icon_button_for(
            ui,
            if extra { "toolbar-more" } else { shown.icon },
            TOOL_ICON,
            active,
            extra || shown.tool.is_some(),
            &hint,
            !extra && shown.tool.is_none(),
        );
        if !extra {
            self.tour_register_tool(shown.name, response.rect);
        }
        let mut chosen = shown.tool.filter(|_| response.clicked() && !extra);
        // A double-click on the Hand puts the stage back to its real size, 100%.
        if !extra && shown.tool == Some(Tool::Hand) && response.double_clicked() {
            self.view_actual_size();
        }
        if self.is_pinned(shown.name) && slot.len() == 1 {
            // A tool put in the strip from the list goes back with a right click, built or not.
            let menu = ui.interact(
                response.rect,
                ui.make_persistent_id(("pinned", shown.name)),
                egui::Sense::click(),
            );
            let remove = tr!(self, "tools-remove-pin");
            menu.context_menu(|ui| {
                if ui.button(&remove).clicked() {
                    self.unpin_tool(shown.name);
                    ui.close();
                }
            });
        }
        if slot.len() < 2 {
            return chosen;
        }
        if !extra {
            corner_mark(ui, response.rect);
        }
        let ctx = ui.ctx().clone();
        let held = response.is_pointer_button_down_on()
            && ctx
                .input(|i| i.pointer.press_start_time().map(|t| i.time - t))
                .is_some_and(|held| held >= HOLD);
        if response.is_pointer_button_down_on() {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(HOLD));
        }
        // A press held long enough opens the list and keeps it open when the button comes up:
        // letting go is not a click on the tool shown, and letting go over a row picks it.
        let from_hold = ui.make_persistent_id(("slot-held", slot[0].name));
        if held {
            ctx.data_mut(|d| d.insert_temp(from_hold, true));
        }
        let released = ctx.input(|i| i.pointer.primary_released());
        let hold_released = released && ctx.data(|d| d.get_temp(from_hold).unwrap_or(false));
        if hold_released {
            ctx.data_mut(|d| d.remove::<bool>(from_hold));
            chosen = None;
        }
        if response.secondary_clicked() || held || (extra && response.clicked()) {
            self.slot_open = Some(slot[0].name);
        }
        if self.slot_open == Some(slot[0].name) {
            let list = egui::Area::new(ui.make_persistent_id(("slot-list", slot[0].name)))
                .order(egui::Order::Foreground)
                .fixed_pos(response.rect.right_top() + egui::vec2(4.0, 0.0))
                .show(&ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        for (index, variant) in slot.iter().enumerate() {
                            // A tool put in the strip is not in the list while it is there.
                            if extra && self.is_pinned(variant.name) {
                                continue;
                            }
                            let (tool, dragged, row) =
                                variant_row(ui, variant, &self.tr(&name_key(variant.icon)));
                            // Let go over a row after holding the cell: that row is picked.
                            let let_go_here = hold_released
                                && ctx.pointer_interact_pos().is_some_and(|p| row.contains(p));
                            let tool = tool.or(variant.tool.filter(|_| let_go_here));
                            if let Some(tool) = tool {
                                self.slot_choice.insert(slot[0].name, index);
                                chosen = Some(tool);
                            }
                            if dragged && extra {
                                self.slot_drag = Some(variant.name);
                            }
                        }
                    });
                });
            // The list goes once something is picked, on Escape, or on a click anywhere else.
            let clicked_elsewhere = ctx.input(|i| i.pointer.any_pressed())
                && ctx
                    .pointer_interact_pos()
                    .is_some_and(|at| !list.response.rect.contains(at));
            let opened_now = response.secondary_clicked()
                || held
                || hold_released
                || (extra && response.clicked());
            if chosen.is_some()
                || ctx.input(|i| i.key_pressed(egui::Key::Escape))
                || (clicked_elsewhere && !opened_now)
            {
                self.slot_open = None;
            }
        }
        chosen
    }
}

/// A row of a slot's list: the tool's picture, name and key. A tool not built is dimmed and
/// does nothing when clicked. Returns the tool picked, whether the row has been dragged, and
/// where the row is.
fn variant_row(ui: &mut Ui, variant: &Variant, name: &str) -> (Option<Tool>, bool, egui::Rect) {
    let built = variant.tool.is_some();
    let ink = if built {
        theme::text()
    } else {
        theme::text_disabled()
    };
    let mut label = egui::RichText::new(name);
    if !built {
        label = label.color(theme::text_disabled());
    }
    let mut button = egui::Button::image_and_text(icons::image(variant.icon, 16.0, ink), label)
        .sense(egui::Sense::click_and_drag());
    if !variant.key.is_empty() {
        button = button.shortcut_text(variant.key);
    }
    let response = ui.add(button);
    if !built {
        response.clone().on_hover_text(chrome::NOT_YET);
    }
    (
        response.clicked().then_some(variant.tool).flatten(),
        response.drag_started(),
        response.rect,
    )
}

/// The small triangle in a cell's corner that says there is a list.
fn corner_mark(ui: &Ui, cell: egui::Rect) {
    let corner = cell.right_bottom() - egui::vec2(3.0, 3.0);
    ui.painter().add(egui::Shape::convex_polygon(
        vec![
            corner,
            corner - egui::vec2(4.0, 0.0),
            corner - egui::vec2(0.0, 4.0),
        ],
        theme::text_dim(),
        egui::Stroke::NONE,
    ));
}
