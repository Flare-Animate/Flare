use super::*;

#[test]
fn spacing_is_compact_but_leaves_room_between_and_around_things() {
    let ctx = egui::Context::default();
    apply(&ctx);
    let style = ctx.global_style();
    let spacing = &style.spacing;
    // Some air between and around controls, but not the loose spacing that made every panel
    // show less than Animate's.
    assert!((3.0..=5.0).contains(&spacing.item_spacing.x));
    assert!((2.0..=4.0).contains(&spacing.item_spacing.y));
    assert!((6..=8).contains(&spacing.window_margin.left));
    assert!(i16::from(PANEL_PADDING.0) > i16::from(GUTTER as i8));
    // A row is a little taller than its text.
    let body = style.text_styles[&TextStyle::Body].size;
    assert!(body <= 12.0);
    assert!(spacing.interact_size.y >= body + 6.0 && spacing.interact_size.y <= 20.0);
}

fn proportional(code: &str) -> Vec<String> {
    definitions(code).families[&egui::FontFamily::Proportional].clone()
}

#[test]
fn the_interface_font_is_first_and_the_languages_own_cjk_font_leads_the_others() {
    for (code, own) in [
        ("ja", "noto-cjk-ja"),
        ("zh-CN", "noto-cjk-zh"),
        ("ko", "noto-cjk-ko"),
    ] {
        let family = proportional(code);
        assert_eq!(family[0], "source-sans-3");
        assert_eq!(family[1], own, "{code}");
        assert_eq!(
            family.iter().filter(|f| f.starts_with("noto-cjk")).count(),
            3,
            "a name in any CJK language still shows"
        );
    }
    // For a language without one, all three follow, in a fixed order.
    assert_eq!(
        proportional("de")[..4],
        ["source-sans-3", "noto-cjk-zh", "noto-cjk-ja", "noto-cjk-ko"]
    );
    assert!(cjk_family("ja").is_some() && cjk_family("de").is_none());
}

#[test]
fn egui_loads_each_embedded_font_and_finds_the_languages_own_name_in_it() {
    let ctx = egui::Context::default();
    apply(&ctx);
    set_cjk_priority(&ctx, "ja");
    // Fonts take a pass to be set up.
    for step in 0..2 {
        let input = egui::RawInput {
            time: Some(f64::from(step)),
            ..egui::RawInput::default()
        };
        ctx.run_ui(input, |_| {}).textures_delta.clear();
    }
    for (code, name) in [("ja", "日本語"), ("zh-CN", "简体中文"), ("ko", "한국어")] {
        let family = cjk_family(code).expect("family");
        let found = ctx.fonts_mut(|f| f.has_glyphs(&FontId::new(14.0, family), name));
        assert!(found, "{code}'s font draws {name}");
    }
}

/// WCAG relative luminance of a color.
fn luminance(c: Color32) -> f32 {
    let channel = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
}

fn contrast(a: Color32, b: Color32) -> f32 {
    let (hi, lo) = (
        luminance(a).max(luminance(b)),
        luminance(a).min(luminance(b)),
    );
    (hi + 0.05) / (lo + 0.05)
}

#[test]
fn every_palette_keeps_text_readable_on_every_surface_and_the_light_one_is_light() {
    for mode in Mode::ALL {
        set_mode(mode);
        for surface in [bg(), chrome(), panel(), panel_raised(), field(), hover()] {
            assert!(
                contrast(text(), surface) >= 7.0,
                "{mode:?} text on {surface:?}"
            );
            assert!(
                contrast(text_dim(), surface) >= 3.5,
                "{mode:?} dim text on {surface:?}"
            );
            assert!(
                contrast(text_strong(), surface) >= contrast(text(), surface),
                "{mode:?} lit text is the stronger"
            );
        }
        assert!(
            contrast(text_disabled(), panel()) >= 1.8,
            "{mode:?} disabled is still seen"
        );
        assert!(contrast(border(), panel()) >= 1.1, "{mode:?} borders show");
        assert!(contrast(accent(), panel()) >= 3.0, "{mode:?} accent shows");
    }
    set_mode(Mode::Dark);
    let dark_panel = luminance(panel());
    set_mode(Mode::Light);
    assert!(luminance(panel()) > 0.7 && dark_panel < 0.05);
    set_mode(Mode::Dark);
}

#[test]
fn a_light_theme_has_pale_panels_and_a_dark_one_dark_panels() {
    for mode in Mode::ALL {
        set_mode(mode);
        if mode.is_light() {
            assert!(luminance(panel()) > 0.4, "{mode:?} is light");
            assert!(
                luminance(text()) < luminance(panel()),
                "{mode:?} draws dark on light"
            );
            assert!(
                luminance(field()) < luminance(panel_raised()),
                "{mode:?}: the inset box is the lower surface"
            );
        } else {
            assert!(luminance(panel()) < 0.05, "{mode:?} is dark");
        }
    }
    set_mode(Mode::Dark);
    let lights = Mode::ALL.iter().filter(|m| m.is_light()).count();
    assert!(
        lights >= 4 && Mode::ALL.len() - lights >= 4,
        "both kinds to choose from"
    );
}

#[test]
fn the_grey_themes_run_from_darkest_to_lightest_as_listed() {
    let greys = [
        Mode::Darkest,
        Mode::Dark,
        Mode::Medium,
        Mode::Light,
        Mode::Lightest,
    ];
    assert_eq!(Mode::ALL[..5], greys, "the greys lead the list");
    let panels: Vec<f32> = greys
        .iter()
        .map(|&m| {
            set_mode(m);
            luminance(panel())
        })
        .collect();
    set_mode(Mode::Dark);
    assert!(panels.windows(2).all(|w| w[0] < w[1]), "{panels:?}");
}

#[test]
fn every_theme_has_its_own_code_and_a_profile_may_name_each() {
    let mut codes: Vec<&str> = Mode::ALL.iter().map(|m| m.code()).collect();
    assert_eq!(
        codes,
        flare_profile::THEMES,
        "profiles know every theme, in order"
    );
    codes.sort_unstable();
    codes.dedup();
    assert_eq!(codes.len(), Mode::ALL.len(), "no two themes share a code");
}

#[test]
fn ground_bars_and_panels_are_three_tones_apart_in_every_palette() {
    for mode in Mode::ALL {
        set_mode(mode);
        let (ground, bars, panels) = (luminance(bg()), luminance(chrome()), luminance(panel()));
        assert!(
            ground < bars && bars < panels,
            "{mode:?}: ground, then bars, then panels, from dark to light"
        );
        // Below about 1.08:1 neighbouring greys read as one surface on most screens.
        assert!(
            contrast(bg(), chrome()) >= 1.08,
            "{mode:?}: a bar stands apart from the gap beside it"
        );
        assert!(
            contrast(chrome(), panel()) >= 1.08,
            "{mode:?}: a panel stands apart from its tab row"
        );
    }
    set_mode(Mode::Dark);
}

#[test]
fn the_mode_is_per_thread_kept_by_code_and_unknown_codes_are_dark() {
    assert_eq!(mode(), Mode::Dark, "dark is the default");
    set_mode(Mode::Light);
    let other = std::thread::spawn(mode).join().expect("thread");
    assert_eq!(other, Mode::Dark, "another thread is not affected");
    assert_eq!(mode(), Mode::Light);
    set_mode(Mode::Dark);
    for m in Mode::ALL {
        assert_eq!(Mode::from_code(m.code()), m);
    }
    assert_eq!(Mode::from_code("neon"), Mode::Dark);
    assert_eq!(Mode::from_code("Dark"), Mode::Dark, "codes are exact");
    assert_eq!(Mode::from_code(""), Mode::Dark);
}

#[test]
fn the_palette_is_applied_to_eguis_own_widgets_in_both_modes() {
    let ctx = egui::Context::default();
    set_mode(Mode::Light);
    apply_palette(&ctx);
    let light = ctx.global_style().visuals.clone();
    assert!(!light.dark_mode && light.panel_fill == panel());
    set_mode(Mode::Dark);
    apply_palette(&ctx);
    let dark = ctx.global_style().visuals.clone();
    assert!(dark.dark_mode && dark.panel_fill == panel());
    assert_ne!(light.panel_fill, dark.panel_fill);
    for mode in Mode::ALL {
        set_mode(mode);
        apply_palette(&ctx);
        let visuals = ctx.global_style().visuals.clone();
        assert_eq!(visuals.dark_mode, !mode.is_light(), "{mode:?}");
        assert_eq!(visuals.panel_fill, panel(), "{mode:?}");
    }
    set_mode(Mode::Dark);
}

#[test]
fn ink_on_a_fill_is_whichever_of_white_and_black_reads_better() {
    for fill in [
        Color32::BLACK,
        Color32::WHITE,
        rgb(0xff, 0xd4, 0x00),
        rgb(0x4c, 0x8d, 0xff),
        rgb(0x13, 0x7a, 0x52),
        rgb(0x76, 0x76, 0x76),
        rgb(0x77, 0x77, 0x77),
    ] {
        let ink = ink_on(fill);
        let other = if ink == Color32::WHITE {
            Color32::BLACK
        } else {
            Color32::WHITE
        };
        assert!(contrast(ink, fill) >= contrast(other, fill), "{fill:?}");
    }
    assert_eq!(ink_on(rgb(0xff, 0xd4, 0x00)), Color32::BLACK);
    assert_eq!(ink_on(rgb(0x1f, 0x6c, 0xe0)), Color32::WHITE);
}

#[test]
fn a_button_filled_with_the_accent_can_be_read_in_every_theme() {
    for mode in Mode::ALL {
        set_mode(mode);
        assert!(
            contrast(ink_on(accent()), accent()) >= 4.5,
            "{mode:?}: the label on {:?}",
            accent()
        );
    }
    set_mode(Mode::Dark);
}
