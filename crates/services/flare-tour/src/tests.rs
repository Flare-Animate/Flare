#![allow(clippy::expect_used)]

use super::*;

const TWO: Tour = Tour {
    id: "two",
    title: "learn-draw-title",
    steps: &[
        Step::new("a", "learn-draw-step-1").on("did-a"),
        Step::new("b", "learn-draw-step-2").opening("open-b"),
    ],
};

#[test]
fn steps_go_forward_and_back_and_the_last_one_finishes_the_tour() {
    let mut run = TourRun::start(TWO);
    assert_eq!((run.index(), run.len()), (0, 2));
    assert!(run.is_first() && !run.is_last());
    run.back();
    assert_eq!(run.index(), 0, "back on the first step stays");
    run.next();
    assert!(run.is_last() && !run.is_finished());
    assert_eq!(run.step().map(|s| s.target), Some("b"));
    run.back();
    assert_eq!(run.step().map(|s| s.target), Some("a"));
    run.next();
    run.next();
    assert!(run.is_finished());
    assert!(run.step().is_none());
    run.next();
    run.back();
    assert!(run.is_finished(), "a finished tour stays finished");
}

#[test]
fn skip_ends_the_tour_where_it_is() {
    let mut run = TourRun::start(TWO);
    run.skip();
    assert!(run.is_finished() && run.step().is_none());
    assert!(!run.observe("did-a"), "nothing to complete once it is over");
}

#[test]
fn only_the_awaited_event_completes_a_step_and_a_manual_step_waits_for_next() {
    let mut run = TourRun::start(TWO);
    assert!(!run.observe("did-b"), "another event changes nothing");
    assert!(!run.observe(""));
    assert_eq!(run.index(), 0);
    assert!(run.observe("did-a"));
    assert_eq!(run.index(), 1);
    assert!(!run.observe("did-a"), "a manual step ignores events");
    assert_eq!(run.index(), 1);
}

#[test]
fn an_empty_tour_is_finished_at_once() {
    const EMPTY: Tour = Tour {
        id: "empty",
        title: "learn-draw-title",
        steps: &[],
    };
    let run = TourRun::start(EMPTY);
    assert!(run.is_finished() && run.is_empty());
    assert!(run.placement(&Targets::default()).is_none());
}

#[test]
fn prepare_is_handed_out_once_per_visit_to_a_step() {
    let mut run = TourRun::start(TWO);
    assert_eq!(run.take_prepare(), None, "step one opens nothing");
    run.next();
    assert_eq!(run.take_prepare(), Some("open-b"));
    assert_eq!(run.take_prepare(), None, "not twice in a row");
    run.back();
    run.next();
    assert_eq!(run.take_prepare(), Some("open-b"), "again on a new visit");
}

#[test]
fn a_target_resolves_to_a_spotlight_or_falls_back_to_the_centre() {
    let mut targets = Targets::default();
    let mut run = TourRun::start(TWO);
    assert_eq!(run.placement(&targets), Some(Placement::Centered));
    let rect = Rect::new(10.0, 20.0, 110.0, 60.0);
    targets.register("a", rect);
    assert_eq!(run.placement(&targets), Some(Placement::Spotlight(rect)));
    targets.clear();
    assert_eq!(run.placement(&targets), Some(Placement::Centered));
    run.next();
    targets.register("a", rect);
    assert_eq!(
        run.placement(&targets),
        Some(Placement::Centered),
        "the other step's target is not this step's"
    );
}

#[test]
fn targets_refuse_what_cannot_be_lit_and_stay_bounded() {
    let mut targets = Targets::default();
    targets.register("flat", Rect::new(0.0, 0.0, 10.0, 0.0));
    targets.register("nan", Rect::new(f32::NAN, 0.0, 10.0, 10.0));
    targets.register("inf", Rect::new(0.0, 0.0, f32::INFINITY, 10.0));
    targets.register("inverted", Rect::new(10.0, 10.0, 0.0, 0.0));
    assert!(targets.is_empty());
    let first = Rect::new(0.0, 0.0, 1.0, 1.0);
    let second = Rect::new(0.0, 0.0, 2.0, 2.0);
    targets.register("x", first);
    targets.register("x", second);
    assert_eq!(targets.get("x"), Some(second), "the last drawing wins");
    for _ in 0..3 {
        for n in 0..600 {
            targets.register(&format!("t{n}"), first);
        }
    }
    assert!(
        targets.len() <= 512,
        "the map is bounded: {}",
        targets.len()
    );
}

#[test]
fn every_tour_has_steps_unique_ids_and_known_prepare_words() {
    let mut ids = std::collections::HashSet::new();
    for tour in TOURS {
        assert!(ids.insert(tour.id), "{} appears twice", tour.id);
        assert!(!tour.steps.is_empty(), "{} has no steps", tour.id);
        assert_eq!(super::tour(tour.id), Some(tour));
        for step in tour.steps {
            assert!(!step.target.is_empty());
            if let Some(word) = step.prepare {
                assert!(
                    [
                        "show-timeline",
                        "show-library",
                        "show-properties",
                        "show-rigs",
                        "show-effects"
                    ]
                    .contains(&word),
                    "{word}"
                );
            }
        }
    }
    assert!(super::tour("nonsense").is_none());
    assert_eq!(TOURS[0].id, "welcome");
}

#[test]
fn every_message_of_every_tour_exists_in_every_language() {
    for language in flare_i18n::Language::ALL {
        let translator = flare_i18n::Translator::new(language);
        for tour in TOURS {
            for key in std::iter::once(tour.title).chain(tour.steps.iter().map(|s| s.text)) {
                assert!(
                    translator.has(key),
                    "{} lacks {key}, used by the {} tour",
                    language.code(),
                    tour.id
                );
            }
        }
        for key in [
            "tour-next",
            "tour-back",
            "tour-skip",
            "tour-done",
            "tour-step",
        ] {
            assert!(translator.has(key), "{} lacks {key}", language.code());
        }
    }
}

#[test]
fn the_tours_describe_themselves_in_the_language_asked() {
    let english = describe(
        &flare_i18n::Translator::new(flare_i18n::Language::English),
        None,
    );
    assert_eq!(english.as_array().map(Vec::len), Some(TOURS.len()));
    assert_eq!(english[0]["id"], "welcome");
    assert_eq!(english[0]["steps"][0]["target"], "menu.file");
    assert_eq!(english[0]["steps"][0]["done"], "next");
    let draw = describe(
        &flare_i18n::Translator::new(flare_i18n::Language::German),
        Some("draw"),
    );
    assert_eq!(draw.as_array().map(Vec::len), Some(1));
    assert_eq!(draw[0]["steps"][0]["done"], "tool.pencil");
    assert_ne!(
        draw[0]["title"], english[1]["title"],
        "German differs from English"
    );
    let none = describe(
        &flare_i18n::Translator::new(flare_i18n::Language::English),
        Some("x"),
    );
    assert_eq!(none.as_array().map(Vec::len), Some(0));
}
