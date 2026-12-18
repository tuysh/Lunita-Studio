//! Production keyboard and pointer paths through the uncluttered page.
mod support;
use gpui_kit::{TestAppContext, test::TestWindowExt};
use lunita_application::Library;
use lunita_domain::Mark;
use support::Manuscript;

#[gpui_kit::test]
fn floating_format_keeps_the_selection_and_never_edits_nearby_letters(cx: &mut TestAppContext) {
    let story = Manuscript::open(cx, "Luna y sal.", 1.);
    story.act(cx, |w, cx| {
        assert!(w.try_find("selection-tools").is_none());
        assert!(w.try_find("history").is_none());
        w.press("ctrl-home", cx);
        for _ in 0..4 {
            w.press("shift-right", cx);
        }
    });
    for id in ["selection-bold", "selection-italic", "selection-underline"] {
        story.act(cx, |w, cx| {
            assert_eq!(w.find_all("selection-tools").len(), 1);
            assert!(w.find(id).visible());
            w.click(id, cx);
        });
    }
    story.act(cx, |w, cx| {
        assert!(
            w.find("selection-stats")
                .label()
                .unwrap()
                .contains("4 caracteres")
        );
        w.press("right", cx);
    });
    story.act(cx, |w, _| assert!(w.try_find("selection-tools").is_none()));
    story.check_saved(cx, "Luna y sal.");
    let body = story.library.example().unwrap().body;
    for mark in [Mark::Bold, Mark::Italic, Mark::Underline] {
        assert!(body.style_at(0).has(mark));
        assert!(body.style_at(3).has(mark));
        assert!(!body.style_at(4).has(mark));
    }
}

#[gpui_kit::test]
fn type_controls_include_text_marks_on_a_small_window(cx: &mut TestAppContext) {
    let story = Manuscript::open(cx, "Sur.", 2.);
    story.act(cx, |w, cx| w.click("typography", cx));
    story.act(cx, |w, cx| {
        let sheet = w.find("text-style").bounds();
        assert!(sheet.left() >= gpui_kit::px(0.) && sheet.right() <= w.viewport_size().width);
        assert!(sheet.top() >= gpui_kit::px(0.) && sheet.bottom() <= w.viewport_size().height);
        for id in [
            "font",
            "font-size",
            "spacing",
            "bold",
            "italic",
            "underline",
            "strikethrough",
            "highlighter",
            "review-spelling",
        ] {
            assert!(w.find(id).visible(), "{id}");
        }
        w.click("larger", cx);
    });
    story.act(cx, |w, cx| w.press("escape", cx));
    story.check_saved(cx, "Sur.");
    assert_eq!(
        story.library.preferences().unwrap().font_size,
        lunita_application::Preferences::default().font_size + 1
    );
}
