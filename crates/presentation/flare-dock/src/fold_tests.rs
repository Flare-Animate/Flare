#![allow(clippy::expect_used)]

use egui::{Pos2, vec2};

use super::*;
use crate::resize::lengths_around;
use crate::{
    DEFAULT_SIDE, MIN_STAGE_SIDE, Plan, arrange::arrange, check, default_layout, simplification,
};

const GAP: f32 = 3.0;
const SIZES: FoldSizes = FoldSizes {
    tab_row: 22.0,
    icons: 34.0,
};

/// Draws nothing in each panel, with the dock's own tidying: only where the panels are matters.
struct Blank;

impl egui_tiles::Behavior<Pane> for Blank {
    fn pane_ui(
        &mut self,
        _ui: &mut egui::Ui,
        _tile: TileId,
        _pane: &mut Pane,
    ) -> egui_tiles::UiResponse {
        egui_tiles::UiResponse::None
    }

    fn tab_title_for_pane(&mut self, pane: &Pane) -> egui::WidgetText {
        pane.title().into()
    }

    fn gap_width(&self, _style: &egui::Style) -> f32 {
        GAP
    }

    fn tab_bar_height(&self, _style: &egui::Style) -> f32 {
        SIZES.tab_row
    }

    fn simplification_options(&self) -> egui_tiles::SimplificationOptions {
        simplification()
    }
}

fn draw(tree: &mut Tree<Pane>, folds: &mut Folds, ctx: &egui::Context) {
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0))),
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        let hidden = folds.before_drawing(tree, ui.available_rect_before_wrap(), GAP, SIZES);
        tree.ui(&mut Blank, ui);
        Folds::after_drawing(tree, hidden);
    });
    output.textures_delta.clear();
}

fn rect_of(tree: &Tree<Pane>, pane: Pane) -> Rect {
    let stack = stack_of(tree, pane).unwrap_or_else(|| find(tree, pane).expect("docked"));
    tree.tiles.rect(stack).expect("drawn")
}

fn drawn(tree: &mut Tree<Pane>, folds: &mut Folds, ctx: &egui::Context) {
    for _ in 0..3 {
        draw(tree, folds, ctx);
    }
}

#[test]
fn the_timeline_folds_down_to_its_tabs_and_the_stage_takes_the_room_until_it_opens() {
    let (ctx, mut tree, mut folds) = (
        egui::Context::default(),
        default_layout().tree,
        Folds::default(),
    );
    drawn(&mut tree, &mut folds, &ctx);
    let (timeline, stage) = (rect_of(&tree, Pane::Timeline), rect_of(&tree, Pane::Stage));

    assert!(
        folds.fold(&tree, Pane::Output),
        "a panel behind the timeline folds its stack"
    );
    assert_eq!(folds.folded(&tree, Pane::Timeline), Some(FoldWay::Down));
    drawn(&mut tree, &mut folds, &ctx);
    assert!((rect_of(&tree, Pane::Timeline).height() - SIZES.tab_row).abs() < 0.5);
    let grown = rect_of(&tree, Pane::Stage).height() - stage.height();
    assert!(
        (grown - (timeline.height() - SIZES.tab_row)).abs() < 1.0,
        "grew {grown}"
    );

    assert!(folds.unfold(&mut tree, Pane::Timeline, GAP));
    drawn(&mut tree, &mut folds, &ctx);
    assert!((rect_of(&tree, Pane::Timeline).height() - timeline.height()).abs() < 1.0);
    assert!((rect_of(&tree, Pane::Stage).height() - stage.height()).abs() < 1.0);
    assert_eq!(folds.folded(&tree, Pane::Timeline), None);
}

#[test]
fn a_stack_beside_the_stage_folds_to_a_column_of_icons_and_opens_as_wide_as_it_was() {
    let (ctx, mut tree, mut folds) = (
        egui::Context::default(),
        default_layout().tree,
        Folds::default(),
    );
    drawn(&mut tree, &mut folds, &ctx);
    let side = rect_of(&tree, Pane::Properties).width();

    assert!(folds.toggle_fold(&mut tree, Pane::Library, GAP));
    assert_eq!(folds.folded(&tree, Pane::Properties), Some(FoldWay::Side));
    drawn(&mut tree, &mut folds, &ctx);
    assert!((rect_of(&tree, Pane::Properties).width() - SIZES.icons).abs() < 0.5);

    assert!(
        !folds.toggle_fold(&mut tree, Pane::Library, GAP),
        "a second toggle opens it"
    );
    drawn(&mut tree, &mut folds, &ctx);
    assert!((rect_of(&tree, Pane::Properties).width() - side).abs() < 1.0);
    let stack = stack_of(&tree, Pane::Library).expect("stack");
    let library = find(&tree, Pane::Library).expect("docked");
    assert!(
        matches!(
            tree.tiles.get(stack),
            Some(Tile::Container(Container::Tabs(tabs))) if tabs.active == Some(library)
        ),
        "the panel it was opened from is in front"
    );
}

#[test]
fn the_last_open_stack_of_a_column_and_panels_outside_a_stack_cannot_fold() {
    let mut tree = arrange(&Plan {
        timeline_on_top: false,
        left: &[],
        right: &[&[Pane::Properties], &[Pane::Color]],
        right_share: 0.25,
    });
    let mut folds = Folds::default();
    let ctx = egui::Context::default();
    drawn(&mut tree, &mut folds, &ctx);
    assert!(folds.fold(&tree, Pane::Properties));
    assert!(!folds.can_fold(&tree, Pane::Color));
    assert!(
        !folds.fold(&tree, Pane::Color),
        "nothing would be left open to take its room"
    );
    assert!(!folds.fold(&tree, Pane::Properties), "already folded");
    for pane in [Pane::Stage, Pane::Tools, Pane::Layers] {
        assert!(!folds.fold(&tree, pane), "{pane:?}");
        assert!(!folds.expand(&mut tree, pane, GAP), "{pane:?}");
    }
    assert_eq!(folds.stacks(&tree).len(), 1);
}

#[test]
fn an_expanded_stack_fills_the_dock_and_everything_comes_back_as_it_was() {
    let (ctx, mut layout, mut folds) =
        (egui::Context::default(), default_layout(), Folds::default());
    layout.set_hidden(Pane::Output, true).expect("hides");
    drawn(&mut layout.tree, &mut folds, &ctx);
    let before: Vec<Rect> = [Pane::Tools, Pane::Stage, Pane::Timeline, Pane::Properties]
        .map(|p| rect_of(&layout.tree, p))
        .to_vec();

    assert!(folds.expand(&mut layout.tree, Pane::Assets, GAP));
    assert!(folds.is_expanded(&layout.tree, Pane::Properties));
    drawn(&mut layout.tree, &mut folds, &ctx);
    assert!(rect_of(&layout.tree, Pane::Properties).width() > 1200.0);
    assert!(
        layout
            .tree
            .tiles
            .is_visible(find(&layout.tree, Pane::Stage).expect("stage")),
        "only hidden while drawn"
    );

    folds.unexpand();
    drawn(&mut layout.tree, &mut folds, &ctx);
    let after: Vec<Rect> = [Pane::Tools, Pane::Stage, Pane::Timeline, Pane::Properties]
        .map(|p| rect_of(&layout.tree, p))
        .to_vec();
    for (b, a) in before.iter().zip(&after) {
        assert!(
            (b.min - a.min).length() < 1.0 && (b.max - a.max).length() < 1.0,
            "{b:?} {a:?}"
        );
    }
    assert!(
        layout.is_hidden(Pane::Output),
        "a hidden panel stays hidden"
    );
}

#[test]
fn expanding_a_folded_stack_opens_it_and_nothing_folds_while_one_is_expanded() {
    let (ctx, mut tree, mut folds) = (
        egui::Context::default(),
        default_layout().tree,
        Folds::default(),
    );
    drawn(&mut tree, &mut folds, &ctx);
    let timeline = rect_of(&tree, Pane::Timeline).height();
    assert!(folds.fold(&tree, Pane::Timeline));
    assert!(folds.expand(&mut tree, Pane::Timeline, GAP));
    assert_eq!(folds.folded(&tree, Pane::Timeline), None);
    drawn(&mut tree, &mut folds, &ctx);
    for pane in [Pane::Timeline, Pane::Properties] {
        assert!(
            !folds.can_fold(&tree, pane) && !folds.fold(&tree, pane),
            "{pane:?}"
        );
    }
    folds.unexpand();
    drawn(&mut tree, &mut folds, &ctx);
    assert!(!folds.any_expanded());
    assert!((rect_of(&tree, Pane::Timeline).height() - timeline).abs() < 1.0);
    assert!(folds.fold(&tree, Pane::Timeline));
}

#[test]
fn a_fold_whose_stack_is_taken_away_is_forgotten() {
    let (ctx, mut layout, mut folds) =
        (egui::Context::default(), default_layout(), Folds::default());
    drawn(&mut layout.tree, &mut folds, &ctx);
    assert!(folds.fold(&layout.tree, Pane::Properties));
    assert!(folds.expand(&mut layout.tree, Pane::Timeline, GAP));
    for pane in DEFAULT_SIDE {
        layout.collapse(pane).expect("collapses");
    }
    layout
        .collapse(Pane::Timeline)
        .expect_err("the timeline stays docked");
    drawn(&mut layout.tree, &mut folds, &ctx);
    assert!(folds.stacks(&layout.tree).is_empty());
    folds.unexpand();
    drawn(&mut layout.tree, &mut folds, &ctx);
    check(&layout).expect("complete");
}

#[test]
fn held_lengths_give_their_room_to_the_stage_and_leave_it_its_least() {
    let lengths = lengths_around(&[600.0, 200.0], &[None, Some(22.0)], Some(0), 800.0);
    assert_eq!(lengths, vec![778.0, 22.0]);
    let lengths = lengths_around(&[600.0, 200.0], &[None, Some(2000.0)], Some(0), 800.0);
    assert_eq!(lengths, vec![MIN_STAGE_SIDE, 800.0 - MIN_STAGE_SIDE]);
    let lengths = lengths_around(
        &[100.0, 300.0, 400.0],
        &[Some(22.0), None, None],
        None,
        800.0,
    );
    assert_eq!(lengths[0], 22.0);
    assert!((lengths[1] - 778.0 * 300.0 / 700.0).abs() < 0.01);
    assert!((lengths[1] + lengths[2] - 778.0).abs() < 0.01);
}
