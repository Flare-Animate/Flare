//! The keyboard shortcut editor: rebinding, refusals, tool letters from the map, several keys to
//! one command, and saving.

use super::*;
use crate::workspace::shortcut_editor::chord_text;

fn shortcut(ws: &Workspace, action: MenuAction) -> Option<String> {
    ws.shortcuts().get(action).map(|a| a.to_string())
}

#[test]
fn the_default_set_shows_the_builtin_keys() {
    let ws = workspace();
    assert_eq!(ws.shortcuts().set(), "flare");
    assert_eq!(
        ws.shortcut_label(MenuAction::Preferences),
        MenuAction::Preferences.shortcut_text()
    );
}

#[test]
fn keys_another_command_holds_are_taken_from_it_and_bad_keys_change_nothing() {
    let mut ws = workspace();
    let before = ws.shortcuts().clone();
    assert!(ws.set_shortcut(MenuAction::Redo, "not keys").is_err());
    assert_eq!(ws.shortcuts(), &before);
    let taken = ws
        .set_shortcut(MenuAction::Redo, "CmdOrCtrl+Z")
        .expect("Undo's keys are taken");
    assert_eq!(taken, Some(MenuAction::Undo));
    assert_eq!(
        shortcut(&ws, MenuAction::Redo).as_deref(),
        Some("CmdOrCtrl+Z")
    );
    assert_eq!(shortcut(&ws, MenuAction::Undo), None);
    let notice = ws
        .shortcut_editor
        .notice
        .clone()
        .expect("the editor says so");
    assert!(notice.contains(&ws.label(MenuAction::Undo)), "{notice}");
    // Reset gives Undo its keys back, from Redo.
    assert_eq!(
        ws.reset_shortcut(MenuAction::Undo).expect("reset"),
        Some(MenuAction::Redo)
    );
    assert_eq!(
        shortcut(&ws, MenuAction::Undo).as_deref(),
        Some("CmdOrCtrl+Z")
    );
    assert_eq!(shortcut(&ws, MenuAction::Redo), None);
    assert!(ws.shortcuts().conflicts().is_empty());
    // Free keys take nothing and say nothing.
    assert_eq!(
        ws.set_shortcut(MenuAction::Redo, "CmdOrCtrl+Alt+K"),
        Ok(None)
    );
    assert!(ws.shortcut_editor.notice.is_none());
}

#[test]
fn a_taken_tool_letter_picks_the_new_tool() {
    let mut ws = workspace();
    // B is the Brush's: given to the Pen, it picks the Pen and the Brush has no letter.
    assert_eq!(
        ws.set_shortcut(MenuAction::ToolPen, "B"),
        Ok(Some(MenuAction::ToolBrush))
    );
    let ctx = egui::Context::default();
    run(&mut ws, &ctx, 0.0);
    ws.set_tool(Tool::Select);
    let mut out = ctx.run_ui(input(0.1, vec![key(Key::B, Modifiers::NONE)]), |ui| {
        ws.show(ui)
    });
    out.textures_delta.clear();
    assert_eq!(ws.tool(), Tool::Pen);
}

#[test]
fn a_rebound_tool_letter_picks_the_tool_and_the_old_letter_does_nothing() {
    let mut ws = workspace();
    ws.set_shortcut(MenuAction::ToolBrush, "W").expect("free");
    let ctx = egui::Context::default();
    run(&mut ws, &ctx, 0.0);
    ws.set_tool(Tool::Select);
    let mut out = ctx.run_ui(input(0.1, vec![key(Key::W, Modifiers::NONE)]), |ui| {
        ws.show(ui)
    });
    out.textures_delta.clear();
    assert_eq!(ws.tool(), Tool::Brush);
    ws.set_tool(Tool::Select);
    let mut out = ctx.run_ui(input(0.2, vec![key(Key::B, Modifiers::NONE)]), |ui| {
        ws.show(ui)
    });
    out.textures_delta.clear();
    assert_eq!(ws.tool(), Tool::Select, "B was given up");
}

#[test]
fn another_set_changes_the_keys_and_drops_edits() {
    let mut ws = workspace();
    ws.set_shortcut(MenuAction::Redo, "CmdOrCtrl+Alt+K")
        .expect("free");
    ws.choose_shortcut_set("opentoonz").expect("set");
    assert_eq!(shortcut(&ws, MenuAction::ToolSelect).as_deref(), Some("S"));
    assert_eq!(
        shortcut(&ws, MenuAction::Redo).as_deref(),
        Some("CmdOrCtrl+Y")
    );
    assert!(ws.choose_shortcut_set("nope").is_err());
    assert_eq!(ws.shortcuts().set(), "opentoonz");
}

#[test]
fn the_window_captures_the_next_key_chord_and_escape_cancels() {
    let mut ws = workspace();
    let ctx = egui::Context::default();
    run(&mut ws, &ctx, 0.0);
    ws.windows.shortcuts = true;
    ws.shortcut_editor.capturing = Some(MenuAction::Redo);
    let chord = Modifiers {
        command: true,
        alt: true,
        ..Modifiers::NONE
    };
    let mut out = ctx.run_ui(input(0.1, vec![key(Key::K, chord)]), |ui| ws.show(ui));
    out.textures_delta.clear();
    assert_eq!(
        shortcut(&ws, MenuAction::Redo).as_deref(),
        Some("CmdOrCtrl+Alt+K")
    );
    assert!(ws.shortcut_editor.capturing.is_none());
    ws.shortcut_editor.capturing = Some(MenuAction::Redo);
    let mut out = ctx.run_ui(input(0.2, vec![key(Key::Escape, Modifiers::NONE)]), |ui| {
        ws.show(ui)
    });
    out.textures_delta.clear();
    assert_eq!(
        shortcut(&ws, MenuAction::Redo).as_deref(),
        Some("CmdOrCtrl+Alt+K")
    );
    assert!(ws.shortcut_editor.capturing.is_none());
}

#[test]
fn chords_are_written_in_the_registry_spelling() {
    assert_eq!(chord_text(Key::F5, Modifiers::SHIFT), "Shift+F5");
    assert_eq!(chord_text(Key::Comma, Modifiers::COMMAND), "CmdOrCtrl+,");
    assert_eq!(chord_text(Key::ArrowUp, Modifiers::NONE), "Up");
}

#[test]
fn edited_shortcuts_are_kept_with_the_preferences_even_against_new_defaults() {
    let mut ws = workspace();
    assert!(
        ws.preferences().shortcuts.is_empty(),
        "the default is not stored"
    );
    ws.choose_shortcut_set("tahoma").expect("set");
    ws.set_shortcut(MenuAction::Redo, "CmdOrCtrl+Alt+K")
        .expect("free");
    let saved = ws.preferences();
    let mut fresh = workspace();
    fresh.apply_preferences(&saved);
    assert_eq!(fresh.shortcuts(), ws.shortcuts());
    // A key a newer default gives another command stays the person's.
    let clashing = Preferences {
        shortcuts: "{\"schema\":1,\"set\":\"flare\",\"bindings\":{\"Close\":\"CmdOrCtrl+O\"}}"
            .into(),
        ..Preferences::default()
    };
    fresh.apply_preferences(&clashing);
    assert_eq!(
        fresh
            .shortcuts()
            .get(MenuAction::Close)
            .map(ToString::to_string)
            .as_deref(),
        Some("CmdOrCtrl+O")
    );
    let corrupt = Preferences {
        shortcuts: "not a shortcut file".into(),
        ..Preferences::default()
    };
    fresh.apply_preferences(&corrupt);
    assert_eq!(fresh.shortcuts(), &flare_menubar::ShortcutMap::default());
}

/// Every piece of text the Keyboard Shortcuts window paints in one pass.
fn editor_text(ws: &mut Workspace, time: f64) -> Vec<String> {
    ws.windows.shortcuts = true;
    let ctx = egui::Context::default();
    // A window is measured on its first pass and drawn on the next.
    run(ws, &ctx, time);
    let mut out = ctx.run_ui(input(time + 0.01, vec![]), |ui| ws.show(ui));
    out.textures_delta.clear();
    out.shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::epaint::Shape::Text(t) => Some(t.galley.job.text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_search_narrows_the_list_by_name_in_the_persons_language_or_by_keys() {
    let mut ws = workspace();
    ws.set_system_locale("de-DE");
    let found = ws.search_shortcuts("speichern unter");
    assert_eq!(found, [MenuAction::SaveAs]);
    // Keys are found the same way in every language.
    assert_eq!(ws.search_shortcuts("cmd+o"), [MenuAction::Open]);
    // The window lists only what the search finds.
    ws.set_shortcut_search("speichern unter");
    let text = editor_text(&mut ws, 0.0);
    assert!(
        text.iter().any(|t| t.starts_with("Speichern unter")),
        "{text:?}"
    );
    assert!(!text.iter().any(|t| t.starts_with("Öffnen")), "{text:?}");
    // Nothing found says so, with what was typed.
    ws.set_shortcut_search("zzzz");
    let text = editor_text(&mut ws, 0.1);
    assert!(text.iter().any(|t| t.contains("zzzz")), "{text:?}");
    // An empty search lists everything again, a long one is cut.
    ws.set_shortcut_search(&"x".repeat(10_000));
    assert_eq!(
        ws.shortcut_editor.query.chars().count(),
        flare_menubar::MAX_SEARCH_CHARS
    );
    ws.set_shortcut_search("");
    assert!(ws.search_shortcuts("").len() > 40);
}

#[test]
fn animates_shortcut_file_is_put_in_force_and_what_was_skipped_is_in_output() {
    let mut ws = workspace();
    let xml = b"<keyboardshortcuts>\
        <keycmd><cmd>File.New</cmd><uchar>J</uchar><mod><cmdkey/></mod></keycmd>\
        <keycmd><cmd>Debug.StepIn</cmd><key>12</key><mod><altkey/></mod></keycmd>\
        </keyboardshortcuts>";
    ws.import_animate_shortcuts(xml);
    assert_eq!(ws.shortcuts().set(), "animate");
    assert_eq!(
        shortcut(&ws, MenuAction::New).as_deref(),
        Some("CmdOrCtrl+J")
    );
    assert!(
        ws.log.iter().any(|l| l.contains("Debug.StepIn")),
        "{:?}",
        ws.log
    );
    assert!(
        ws.status().is_some_and(|s| s.contains('1')),
        "the summary counts: {:?}",
        ws.status()
    );

    // A file that is not Animate's leaves the shortcuts in force alone and says why.
    let before = ws.shortcuts().clone();
    ws.import_animate_shortcuts(b"<a></b>");
    assert_eq!(ws.shortcuts(), &before);
    assert!(ws.shortcut_editor.error.is_some());
    assert!(ws.status().is_some_and(|s| s.contains("XML")));
}

#[test]
fn the_shortcut_list_asks_the_shell_for_animates_file() {
    let mut ws = workspace();
    let ctx = egui::Context::default();
    let label = ws.interface_text("shortcuts-import-animate");
    let mut at = None;
    for step in 0..3 {
        let mut out = ctx.run_ui(input(f64::from(step) * 0.1, vec![]), |ui| {
            ws.shortcut_editor_ui(ui);
        });
        out.textures_delta.clear();
        for shape in &out.shapes {
            if let egui::epaint::Shape::Text(t) = &shape.shape
                && t.galley.text() == label
            {
                at = Some(t.visual_bounding_rect().center());
            }
        }
    }
    let at = at.expect("the button is drawn");
    let click = |pressed| Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    for (time, events) in [
        (0.5, vec![Event::PointerMoved(at)]),
        (0.6, vec![click(true)]),
        (0.7, vec![click(false)]),
    ] {
        let mut out = ctx.run_ui(input(time, events), |ui| ws.shortcut_editor_ui(ui));
        out.textures_delta.clear();
    }
    assert_eq!(
        ws.take_dialog(),
        Some(DialogRequest::ImportAnimateShortcuts)
    );
}

// A command or tool with several shortcuts: every one of them runs it, one can be taken off
// without the others, and they are kept with the preferences.

fn drawn_once_keys() -> (egui::Context, Workspace) {
    let (ctx, mut ws) = (egui::Context::default(), workspace());
    run(&mut ws, &ctx, 0.0);
    rect(&mut ws);
    (ctx, ws)
}

fn all_keys(ws: &Workspace, action: MenuAction) -> Vec<String> {
    ws.shortcuts()
        .keys(action)
        .iter()
        .map(ToString::to_string)
        .collect()
}

fn press(ws: &mut Workspace, ctx: &egui::Context, time: f64, k: Key, mods: Modifiers) {
    pass(ws, ctx, input(time, vec![key(k, mods)]));
}

#[test]
fn a_tool_with_two_letters_is_picked_by_either_and_shift_counts() {
    let (ctx, mut ws) = drawn_once_keys();
    // W is a letter nothing has; J is Object Drawing's.
    assert_eq!(ws.add_shortcut(MenuAction::ToolBrush, "W"), Ok(None));
    assert_eq!(ws.add_shortcut(MenuAction::ToolBrush, "Shift+U"), Ok(None));
    assert_eq!(all_keys(&ws, MenuAction::ToolBrush), ["B", "W", "Shift+U"]);
    for (time, k, mods) in [
        (0.1, Key::B, Modifiers::NONE),
        (0.3, Key::W, Modifiers::NONE),
        (0.5, Key::U, Modifiers::SHIFT),
    ] {
        ws.set_tool(Tool::Select);
        press(&mut ws, &ctx, time, k, mods);
        assert_eq!(ws.tool(), Tool::Brush, "{k:?} with {mods:?}");
    }
    // U alone is not Shift+U.
    ws.set_tool(Tool::Select);
    press(&mut ws, &ctx, 0.7, Key::U, Modifiers::NONE);
    assert_ne!(ws.tool(), Tool::Brush);
    // Taking W off leaves the others.
    assert!(ws.remove_shortcut(MenuAction::ToolBrush, "W"));
    assert!(
        !ws.remove_shortcut(MenuAction::ToolBrush, "W"),
        "it is gone"
    );
    assert_eq!(all_keys(&ws, MenuAction::ToolBrush), ["B", "Shift+U"]);
    ws.set_tool(Tool::Select);
    press(&mut ws, &ctx, 0.9, Key::W, Modifiers::NONE);
    assert_ne!(ws.tool(), Tool::Brush, "W no longer picks the Brush");
}

#[test]
fn a_second_chord_runs_the_command_with_or_without_a_native_menu() {
    for native in [false, true] {
        let (ctx, mut ws) = drawn_once_keys();
        ws.native_menu = native;
        ws.add_shortcut(MenuAction::Undo, "CmdOrCtrl+Alt+U")
            .expect("a free chord");
        assert_eq!(
            all_keys(&ws, MenuAction::Undo),
            ["CmdOrCtrl+Z", "CmdOrCtrl+Alt+U"]
        );
        press(
            &mut ws,
            &ctx,
            0.1,
            Key::U,
            Modifiers::COMMAND | Modifiers::ALT,
        );
        assert_eq!(drawing_count(&ws), 0, "undone by the second chord");
        // The first chord is the native menu's to run; without one the workspace runs it.
        ws.redo();
        press(&mut ws, &ctx, 0.2, Key::Z, Modifiers::COMMAND);
        let expected = if native { 1 } else { 0 };
        assert_eq!(drawing_count(&ws), expected, "native menu: {native}");
        // The menu item shows the first.
        assert_eq!(
            ws.shortcuts()
                .get(MenuAction::Undo)
                .map(ToString::to_string)
                .as_deref(),
            Some("CmdOrCtrl+Z")
        );
    }
}

#[test]
fn adding_keys_another_command_has_takes_only_those_and_too_many_is_refused() {
    let mut ws = workspace();
    ws.add_shortcut(MenuAction::Redo, "CmdOrCtrl+Alt+R")
        .expect("free");
    // Undo takes Redo's second chord; Redo keeps its first.
    assert_eq!(
        ws.add_shortcut(MenuAction::Undo, "CmdOrCtrl+Alt+R"),
        Ok(Some(MenuAction::Redo))
    );
    assert!(
        !all_keys(&ws, MenuAction::Redo).is_empty(),
        "Redo keeps a key"
    );
    let notice = ws.shortcut_editor.notice.clone().expect("said so");
    assert!(notice.contains(&ws.label(MenuAction::Redo)), "{notice}");
    // Up to the most a command may have; one more changes nothing and says why.
    for keys in ["CmdOrCtrl+Alt+1", "CmdOrCtrl+Alt+2"] {
        ws.add_shortcut(MenuAction::Undo, keys).expect("room");
    }
    assert_eq!(
        all_keys(&ws, MenuAction::Undo).len(),
        flare_menubar::MAX_KEYS_PER_COMMAND
    );
    let before = ws.shortcuts().clone();
    let refused = ws
        .add_shortcut(MenuAction::Undo, "CmdOrCtrl+Alt+3")
        .expect_err("too many");
    assert!(refused.contains('4'), "{refused}");
    assert_eq!(ws.shortcuts(), &before);
    // Change replaces them all with one.
    ws.set_shortcut(MenuAction::Undo, "CmdOrCtrl+Z")
        .expect("own key");
    assert_eq!(all_keys(&ws, MenuAction::Undo), ["CmdOrCtrl+Z"]);
}

#[test]
fn several_keys_are_kept_with_the_preferences() {
    let mut ws = workspace();
    assert_eq!(
        ws.add_shortcut(MenuAction::ToolPencil, "W"),
        Ok(None),
        "free"
    );
    ws.add_shortcut(MenuAction::Save, "CmdOrCtrl+Alt+S")
        .expect("free");
    let saved = ws.preferences_json().expect("json");
    let mut fresh = workspace();
    fresh.restore_preferences(&saved).expect("restored");
    assert_eq!(all_keys(&fresh, MenuAction::ToolPencil), ["Y", "W"]);
    assert_eq!(
        all_keys(&fresh, MenuAction::Save),
        ["CmdOrCtrl+S", "CmdOrCtrl+Alt+S"]
    );
    assert_eq!(fresh.shortcuts(), ws.shortcuts());
}
