//! The bars at phone width: the status bar and the bar above the stage keep every control inside
//! the window and no two controls on top of each other, which is what the browser build showed
//! at 390 points before the bars gave way (the scene's name ran under the buttons, and the
//! status bar's facts ran off its left edge).

use super::*;

type Nodes = Vec<(egui::accesskit::NodeId, Rect, Option<String>)>;

fn nodes(ws: &mut Workspace, area: Rect, draw: impl Fn(&mut Workspace, &mut egui::Ui)) -> Nodes {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let mut last = Vec::new();
    for step in 0..3 {
        let mut out = ctx.run_ui(input(f64::from(step) * 0.1, vec![]), |ui| {
            ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| draw(ws, ui));
        });
        out.textures_delta.clear();
        last = out
            .platform_output
            .accesskit_update
            .into_iter()
            .flat_map(|u| u.nodes)
            .filter_map(|(id, n)| {
                let b = n.bounds()?;
                let rect = Rect::from_min_max(
                    Pos2::new(b.x0 as f32, b.y0 as f32),
                    Pos2::new(b.x1 as f32, b.y1 as f32),
                );
                Some((id, rect, n.label().map(str::to_owned)))
            })
            .collect();
    }
    last
}

/// The controls that can be pressed or read: nodes of a size that is not the whole window.
fn controls(all: &Nodes, area: Rect) -> Vec<(Rect, Option<String>)> {
    all.iter()
        .filter(|(_, r, _)| r.width() > 1.0 && r.height() > 1.0 && r.width() < area.width() * 0.95)
        .map(|(_, r, l)| (*r, l.clone()))
        .collect()
}

fn assert_inside_and_apart(found: &[(Rect, Option<String>)], area: Rect, what: &str) {
    assert!(!found.is_empty(), "{what} drew nothing");
    for (rect, label) in found {
        assert!(
            rect.left() >= area.left() - 1.0 && rect.right() <= area.right() + 1.0,
            "{what}: {label:?} at {rect:?} is outside {area:?}"
        );
    }
    for (i, (a, la)) in found.iter().enumerate() {
        for (b, lb) in &found[i + 1..] {
            let overlap = a.intersect(*b);
            // Containers hold their children; two siblings overlapping is the fault.
            let nested = a.contains_rect(*b) || b.contains_rect(*a);
            assert!(
                nested || overlap.width() < 2.0 || overlap.height() < 2.0,
                "{what}: {la:?} {a:?} runs over {lb:?} {b:?}"
            );
        }
    }
}

#[test]
fn the_bar_above_the_stage_keeps_the_name_and_the_buttons_apart_at_phone_width() {
    let mut ws = workspace();
    ws.set_touch(true);
    let area = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(340.0, 80.0));
    let all = nodes(&mut ws, area, |ws, ui| ws.stage_bar(ui));
    let found = controls(&all, area);
    assert_inside_and_apart(&found, area, "stage bar at 340");
    assert!(
        found.len() >= 8,
        "the name and the buttons are all there: {}",
        found.len()
    );
}

#[test]
fn the_status_bar_keeps_every_control_inside_at_phone_width_and_shows_the_facts_when_wide() {
    let mut ws = workspace();
    let phone = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(390.0, 24.0));
    let all = nodes(&mut ws, phone, |ws, ui| ws.status_bar(ui));
    assert_inside_and_apart(&controls(&all, phone), phone, "status bar at 390");

    let wide = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(1280.0, 24.0));
    let all = nodes(&mut ws, wide, |ws, ui| ws.status_bar(ui));
    let facts = controls(&all, wide)
        .iter()
        .any(|(_, l)| l.as_deref().is_some_and(|l| l.contains(" px")));
    assert!(facts, "the document's size is shown when there is room");
}
