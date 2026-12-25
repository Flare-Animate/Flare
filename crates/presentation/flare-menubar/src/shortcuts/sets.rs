//! The named shortcut sets, as data. `flare` is the built-in table (`MenuAction::shortcut` and
//! `tool_key`); each other set is a short list of what it moves, in the spirit of the tool's own
//! presets (OpenToonz `shortcuts/*.ini`, Animate's defaults, Tahoma2D's, Toon Boom Harmony's,
//! CELSYS RETAS's, FlipaClip's and Adobe's). The ids are the ones `flare-profile` lets a profile
//! name.
//!
//! The old presets are full `.ini` files with hundreds of lines, most of them empty: only about
//! twenty keys in each differ from the tool's own defaults. These tables carry those moves and
//! leave every other command on the Flare key it already has.

use crate::MenuAction as A;
use crate::MenuAction;

/// The set a new install starts with.
pub const DEFAULT_SET: &str = "flare";

/// Every set, `flare-profile`'s `SHORTCUT_SETS` among them.
pub const SHORTCUT_SET_IDS: [&str; 9] = [
    "flare",
    "opentoonz",
    "animate",
    "tahoma",
    "adobe",
    "flash",
    "harmony",
    "retas",
    "flipaclip",
];

const OPENTOONZ: &[(MenuAction, &str)] = &[
    (A::ToolSelect, "S"),
    (A::ToolSubselection, "A"),
    (A::ToolInkBottle, "U"),
    (A::ToolBucket, "F"),
    (A::ToolEyedropper, "K"),
    (A::ToolText, "Y"),
    (A::ToolPencil, "J"),
    // J is the Pencil here, so Object Drawing is beside it.
    (A::ToggleObjectDrawing, "Shift+J"),
    (A::Redo, "CmdOrCtrl+Y"),
];

const ANIMATE: &[(MenuAction, &str)] = &[(A::Redo, "CmdOrCtrl+Y")];

const TAHOMA: &[(MenuAction, &str)] = &[
    (A::ToolSelect, "S"),
    (A::ToolSubselection, "A"),
    (A::ToolInkBottle, "U"),
    (A::ToolBucket, "G"),
    (A::ToolPolyStar, "W"),
    (A::ToolPencil, "J"),
    (A::ToggleObjectDrawing, "Shift+J"),
    (A::Redo, "CmdOrCtrl+Y"),
];

/// Adobe's `otadobe.ini`: shape and paint tools on Option (Alt) letters, and the timeline's
/// Home/End and comma/period, with Enter for playback and Ctrl+Enter to enter a group.
const ADOBE: &[(MenuAction, &str)] = &[
    (A::ToolSelect, "Alt+V"),
    (A::ToolSubselection, "Alt+A"),
    (A::ToolFreeTransform, "Alt+Q"),
    (A::ToolBrush, "Alt+B"),
    (A::ToolEraser, "Alt+E"),
    (A::ToolBucket, "Alt+K"),
    (A::ToolEyedropper, "Alt+I"),
    (A::ToolZoom, "Alt+Z"),
    (A::ToolRectangle, "Alt+R"),
    (A::ZoomIn, "CmdOrCtrl+="),
    (A::ZoomOut, "CmdOrCtrl+-"),
    (A::ActualSize, "Shift+Z"),
    (A::BringForward, "CmdOrCtrl+Up"),
    (A::BringToFront, "CmdOrCtrl+Shift+Up"),
    (A::SendBackward, "CmdOrCtrl+Down"),
    (A::SendToBack, "CmdOrCtrl+Shift+Down"),
    (A::Group, "CmdOrCtrl+G"),
    (A::Ungroup, "CmdOrCtrl+Shift+G"),
    (A::BreakApart, "CmdOrCtrl+B"),
    (A::SelectAll, "Shift+A"),
    (A::Delete, "Delete"),
    (A::New, "CmdOrCtrl+N"),
    (A::Preferences, "CmdOrCtrl+U"),
    (A::EditSymbol, "CmdOrCtrl+Enter"),
    (A::ExitSymbol, "Backspace"),
    (A::TestMovie, "Alt+P"),
    (A::InsertKeyframe, "CmdOrCtrl+F6"),
    (A::PlayPause, "Enter"),
    (A::ToggleOnionSkin, "CmdOrCtrl+Alt+O"),
    (A::StepBackward, ","),
    (A::StepForward, "."),
    (A::Rewind, "Home"),
    (A::GoToEnd, "End"),
];

/// Flash's `otflash.ini`: Animate's timeline keys, with playback on Enter and frames stepped with
/// Ctrl+comma and Ctrl+period.
const FLASH: &[(MenuAction, &str)] = &[
    (A::Group, "CmdOrCtrl+G"),
    (A::Ungroup, "CmdOrCtrl+Shift+G"),
    (A::ToggleOnionSkin, "Alt+Shift+O"),
    (A::PlayPause, "Enter"),
    (A::StepBackward, "CmdOrCtrl+,"),
    (A::StepForward, "CmdOrCtrl+."),
    (A::Preferences, "CmdOrCtrl+U"),
    (A::SelectAll, "CmdOrCtrl+A"),
];

/// Toon Boom Harmony's `otharmony.ini`: tools on Option (Alt) letters and digits, frames on the
/// arrow-free period, and Page Up/Page Down to reorder a selection.
const HARMONY: &[(MenuAction, &str)] = &[
    (A::ToolSelect, "Alt+S"),
    (A::ToolSubselection, "Alt+Q"),
    (A::ToolFreeTransform, "Shift+T"),
    (A::ToolBrush, "Alt+B"),
    (A::ToolEraser, "Alt+E"),
    (A::ToolBucket, "Alt+I"),
    (A::ToolRectangle, "Alt+7"),
    (A::ToolEyedropper, "Alt+D"),
    (A::ToolText, "Alt+9"),
    (A::ToolZoom, "Alt+Z"),
    (A::ZoomIn, "Alt+2"),
    (A::ZoomOut, "Alt+1"),
    (A::BringForward, "CmdOrCtrl+PageUp"),
    (A::BringToFront, "CmdOrCtrl+Shift+PageUp"),
    (A::SendBackward, "CmdOrCtrl+Shift+PageDown"),
    (A::SendToBack, "CmdOrCtrl+PageDown"),
    (A::Group, "CmdOrCtrl+G"),
    (A::Ungroup, "CmdOrCtrl+Shift+G"),
    (A::Delete, "Delete"),
    (A::New, "CmdOrCtrl+N"),
    (A::Preferences, "CmdOrCtrl+U"),
    (A::InsertBlankKeyframe, "Alt+Shift+R"),
    (A::RemoveFrame, "-"),
    (A::TestMovie, "Alt+P"),
    (A::PlayPause, "CmdOrCtrl+Enter"),
    (A::ToggleOnionSkin, "Alt+O"),
    (A::Redo, "CmdOrCtrl+Shift+Z"),
    (A::SelectAll, "CmdOrCtrl+A"),
];

/// CELSYS RETAS's `otretas.ini`: much of Adobe's layout, with Home and End for the ends of the
/// timeline.
const RETAS: &[(MenuAction, &str)] = &[
    (A::ToolSelect, "Alt+V"),
    (A::ToolSubselection, "Alt+A"),
    (A::ToolFreeTransform, "Alt+Q"),
    (A::ToolBrush, "Alt+B"),
    (A::ToolEraser, "Alt+E"),
    (A::ToolBucket, "Alt+K"),
    (A::ToolEyedropper, "Alt+I"),
    (A::ToolZoom, "Alt+Z"),
    (A::ToolRectangle, "Alt+R"),
    (A::ZoomIn, "CmdOrCtrl+="),
    (A::ZoomOut, "CmdOrCtrl+-"),
    (A::ActualSize, "Shift+Z"),
    (A::BringForward, "CmdOrCtrl+Up"),
    (A::BringToFront, "CmdOrCtrl+Shift+Up"),
    (A::SendBackward, "CmdOrCtrl+Down"),
    (A::SendToBack, "CmdOrCtrl+Shift+Down"),
    (A::Group, "CmdOrCtrl+G"),
    (A::Ungroup, "CmdOrCtrl+Shift+G"),
    (A::BreakApart, "CmdOrCtrl+B"),
    (A::SelectAll, "Shift+A"),
    (A::Delete, "Delete"),
    (A::New, "CmdOrCtrl+N"),
    (A::Preferences, "CmdOrCtrl+U"),
    (A::EditSymbol, "CmdOrCtrl+Enter"),
    (A::ExitSymbol, "Backspace"),
    (A::TestMovie, "Alt+P"),
    (A::InsertKeyframe, "CmdOrCtrl+F6"),
    (A::PlayPause, "Enter"),
    (A::ToggleOnionSkin, "CmdOrCtrl+Alt+O"),
    (A::StepBackward, ","),
    (A::StepForward, "."),
    (A::Rewind, "Home"),
    (A::GoToEnd, "End"),
];

/// FlipaClip's `otflipaclip.ini`: the bucket on F, playback on Space, and the arrow keys to step.
const FLIPACLIP: &[(MenuAction, &str)] = &[
    (A::ToolBucket, "F"),
    (A::Duplicate, "CmdOrCtrl+D"),
    (A::Redo, "CmdOrCtrl+Shift+Z"),
    (A::SelectAll, "CmdOrCtrl+A"),
    (A::Delete, "Delete"),
    (A::Preferences, "CmdOrCtrl+U"),
    (A::InsertFrame, "CmdOrCtrl+Shift+N"),
    (A::PlayPause, "Space"),
    (A::StepBackward, "Left"),
    (A::StepForward, "Right"),
];

/// The bindings of a set; an unknown id gives none.
pub fn set_bindings(id: &str) -> Vec<(MenuAction, &'static str)> {
    let moves: &[(MenuAction, &str)] = match id {
        "flare" => &[],
        "opentoonz" => OPENTOONZ,
        "animate" => ANIMATE,
        "tahoma" => TAHOMA,
        "adobe" => ADOBE,
        "flash" => FLASH,
        "harmony" => HARMONY,
        "retas" => RETAS,
        "flipaclip" => FLIPACLIP,
        _ => return Vec::new(),
    };
    let mut out: Vec<(MenuAction, &'static str)> = MenuAction::ALL
        .into_iter()
        .filter_map(|a| a.shortcut().or_else(|| a.tool_key()).map(|k| (a, k)))
        .collect();
    // A key a set moves somewhere is taken from the Flare command that had it, whichever comes
    // first in the menu (OpenToonz's Selection on S leaves Smooth without a key).
    out.retain(|(action, key)| {
        moves
            .iter()
            .all(|(moved, taken)| moved == action || !taken.eq_ignore_ascii_case(key))
    });
    for (action, key) in moves {
        match out.iter_mut().find(|(a, _)| a == action) {
            Some(slot) => slot.1 = key,
            None => out.push((*action, key)),
        }
    }
    out
}
