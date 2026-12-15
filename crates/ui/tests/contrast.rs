//! Check the rendered palette, including the overlays used by selected cards.
use gpui_kit::{Hsla, TestAppContext, component::ActiveTheme};
use lunita_application::Preferences;
use lunita_ui::theme;

fn luminance(color: Hsla) -> f32 {
    // WCAG relative luminance for sRGB. Compare solid text against
    // the composited surface, without rounding the result.
    let linear = |c: f32| {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let rgb = color.to_rgb();
    0.2126 * linear(rgb.r) + 0.7152 * linear(rgb.g) + 0.0722 * linear(rgb.b)
}

#[gpui_kit::test]
fn small_text_remains_legible_on_editor_surfaces_in_both_themes(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    cx.update(|cx| {
        let mut prefs = Preferences::default();
        for dark in [false, true] {
            prefs.dark = dark;
            theme::apply(&prefs, cx);
            let t = cx.theme();
            assert_eq!(t.is_dark(), dark);
            assert!((0.25..=0.35).contains(&t.overlay.a));
            let (added, added_ink) = theme::revision(true, cx);
            let (removed, removed_ink) = theme::revision(false, cx);
            let tag = theme::tag(cx);
            let card = t.background.blend(t.primary.opacity(0.055));
            for (name, text, surface) in [
                ("editor", t.foreground, t.background),
                ("confirm purge", t.button_danger_foreground, t.button_danger),
                (
                    "confirm purge hover",
                    t.button_danger_foreground,
                    t.button_danger_hover,
                ),
                (
                    "confirm purge pressed",
                    t.button_danger_foreground,
                    t.button_danger_active,
                ),
                (
                    "empty trash",
                    t.danger,
                    t.background.blend(t.danger.opacity(0.1)),
                ),
                ("added passage", t.foreground, added),
                ("removed passage", t.foreground, removed),
                ("added key", added_ink, added),
                ("removed key", removed_ink, removed),
                (
                    "word count and placeholders",
                    t.muted_foreground,
                    t.background,
                ),
                ("inactive pane and goal", t.muted_foreground, t.sidebar),
                ("active pane", t.sidebar_accent_foreground, t.sidebar_accent),
                ("selected synopsis", t.muted_foreground, t.sidebar_accent),
                ("tag", tag, card.blend(tag.opacity(0.09))),
                ("active tab", t.primary_foreground, t.primary),
                (
                    "recovery notice",
                    t.danger,
                    t.background.blend(t.danger.opacity(0.08)),
                ),
            ] {
                let a = luminance(text);
                let b = luminance(surface);
                let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                assert!(ratio >= 4.5, "{name}, dark={dark}, contrast={ratio:.2}");
            }
        }
    });
}
