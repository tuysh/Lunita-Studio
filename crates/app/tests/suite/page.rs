//! Production keyboard and pointer paths through the uncluttered page.
use crate::support::Manuscript;
use gpui_kit::{TestAppContext, test::TestWindowExt};
use lunita_application::Library;
use lunita_domain::Mark;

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

#[gpui_kit::test]
fn view_bar_switches_modes_and_leaves_the_page_clear_in_focus_mode(cx: &mut TestAppContext) {
    let story = Manuscript::open(cx, "La tarde.", 1.);
    for (i, id) in [
        (1usize, "planning-list"),
        (2, "planning-list"),
        (3, "atlas-map"),
        (0, "typography"),
    ] {
        story.act(cx, |w, cx| {
            assert!(w.find("view-bar").visible());
            assert_eq!(w.find_all("settings").len(), 1);
            let settings = w.find("settings").bounds();
            let mode = w.find(("mode", i)).bounds();
            assert_eq!(settings.left(), mode.left());
            assert_eq!(settings.size.width, mode.size.width);
            // Vertical pixel rounding can differ between rows.
            assert!((settings.size.height - mode.size.height).abs() <= gpui_kit::px(1.));
            w.click(("mode", i), cx);
        });
        story.act(cx, |w, _| {
            assert!(w.find(id).visible());
            assert_eq!(w.find(("mode", i)).selected(), Some(true));
        });
    }
    story.act(cx, |w, cx| {
        w.click("binder", cx);
        w.render_frame(cx);
        assert!(w.try_find("tree").is_none());
        assert!(w.find("view-bar").visible());
        assert_eq!(w.find_all("settings").len(), 1);
        w.press("f11", cx);
        w.render_frame(cx);
        assert!(w.try_find("view-bar").is_none());
        w.press("escape", cx);
        w.render_frame(cx);
        assert!(w.find("view-bar").visible());
        w.click("settings", cx);
    });
    story.act(cx, |w, cx| {
        use gpui_kit::test::TestQueryExt;
        let field = w.find_by_label("Barra de vistas");
        w.within("popup-menu")
            .click(field.path().last().unwrap().clone(), cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.try_find("view-bar").is_none());
        assert!(w.find("view").visible());
        assert_eq!(w.find_all("settings").len(), 1);
        assert!(w.focused(cx).is_some());
        w.input(" La noche.", cx);
    });
    story.check_saved(cx, "La tarde. La noche.");
    let saved = story.library.preferences().unwrap();
    assert!(!saved.view_bar && !saved.binder);
}

#[gpui_kit::test]
fn escape_hides_formatting_without_losing_the_selected_passage(cx: &mut TestAppContext) {
    let story = Manuscript::open(cx, "Lejos de casa.", 1.);
    story.act(cx, |w, cx| {
        w.press("ctrl-home", cx);
        for _ in 0..5 {
            w.press("shift-right", cx);
        }
    });
    story.act(cx, |w, cx| {
        assert!(w.find("selection-tools").visible());
        w.press("escape", cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.try_find("selection-tools").is_none());
        assert!(
            w.find("selection-stats")
                .label()
                .unwrap()
                .contains("5 caracteres")
        );
        w.input("Cerca", cx);
        w.press("shift-left", cx);
    });
    story.act(cx, |w, _| assert!(w.find("selection-tools").visible()));
    story.check_saved(cx, "Cerca de casa.");
}

#[gpui_kit::test]
fn new_story_at_double_scale_can_edit_the_folder_and_cancel(cx: &mut TestAppContext) {
    use gpui_kit::test::TestQueryExt;
    let story = Manuscript::open(cx, "Una tarde.", 2.);
    story.act(cx, |w, cx| w.press("ctrl-shift-n", cx));
    story.act(cx, |w, cx| {
        let bounds = w.find("create-story").bounds();
        assert!(bounds.bottom() <= w.viewport_size().height);
        assert!(bounds.right() <= w.viewport_size().width);
        w.click("folder-name", cx);
    });
    story.act(cx, |w, cx| {
        assert_eq!(
            w.find_by_label("Carpeta de destino").value(),
            story.library.default_dir().to_str()
        );
        w.click("story-back", cx);
    });
    story.check_saved(cx, "Una tarde.");
}
