//! Native routes for review, word menus, saving and the app's actual dictionary.
mod support;
use gpui_kit::{
    TestAppContext,
    test::{TestQueryExt, TestWindowExt},
};
use lunita_application::Library;
use support::Manuscript;

#[gpui_kit::test]
fn review_replaces_in_order_removes_duplicates_and_can_undo(cx: &mut TestAppContext) {
    let story = Manuscript::open(cx, "🌙 El pajaro paso por el el arbol.", 1.);
    story.act(cx, |w, cx| {
        w.press("ctrl-home", cx);
        w.press("f3", cx);
    });
    story.act(cx, |w, cx| {
        assert_eq!(
            w.find("issue-word").label(),
            Some("Palabra desconocida · pajaro")
        );
        w.press("enter", cx);
    });
    story.act(cx, |w, cx| {
        assert_eq!(w.find("issue-word").label(), Some("Palabra repetida · el"));
        w.click(("suggestion", 0usize), cx);
    });
    story.act(cx, |w, cx| {
        assert_eq!(
            w.find("issue-word").label(),
            Some("Palabra desconocida · arbol")
        );
        w.press("enter", cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.find("review-done").visible());
        w.press("ctrl-z", cx);
    });
    story.act(cx, |w, cx| {
        assert_eq!(
            w.find("issue-word").label(),
            Some("Palabra desconocida · arbol")
        );
        w.click("close-review", cx);
    });
    story.act(cx, |w, _| assert!(w.find("history").visible()));
    story.check_saved(cx, "🌙 El pájaro paso por el arbol.");
}

#[gpui_kit::test]
fn learning_and_forgetting_live_in_the_project_ignoring_does_not(cx: &mut TestAppContext) {
    let story = Manuscript::open(cx, "Atherlyon y Atherlyon, Nirevelia.", 1.);
    story.act(cx, |w, cx| w.click("review-spelling", cx));
    story.act(cx, |w, cx| {
        assert_eq!(
            w.find("issue-word").label(),
            Some("Palabra desconocida · Atherlyon")
        );
        w.click("learn-word", cx);
    });
    story.act(cx, |w, cx| {
        assert_eq!(
            w.find("issue-word").label(),
            Some("Palabra desconocida · Nirevelia")
        );
        w.click("ignore-word", cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.find("review-done").visible());
        w.click("review-dictionary", cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.find_by_label("Olvidar Atherlyon").visible());
        w.click("clear-ignored", cx);
    });
    story.act(cx, |w, cx| {
        assert_eq!(
            w.find("issue-word").label(),
            Some("Palabra desconocida · Nirevelia")
        );
        w.click("review-dictionary", cx);
    });
    story.act(cx, |w, cx| w.click(("forget-word", 0usize), cx));
    story.act(cx, |w, cx| {
        assert!(w.find("dictionary-empty").visible());
        w.click("back-to-review", cx);
    });
    story.act(cx, |w, cx| w.press("shift-f3", cx));
    story.act(cx, |w, cx| {
        assert_eq!(
            w.find("issue-word").label(),
            Some("Palabra desconocida · Atherlyon")
        );
        w.click("learn-word", cx);
    });
    story.act(cx, |w, cx| w.click("ignore-word", cx));
    story.check_saved(cx, "Atherlyon y Atherlyon, Nirevelia.");
    let saved = story.library.example().unwrap();
    assert_eq!(
        saved.project.vocabulary().words().collect::<Vec<_>>(),
        ["Atherlyon"]
    );
}

#[gpui_kit::test]
fn keyboard_menu_suggests_an_accent_without_expanding_a_selection(cx: &mut TestAppContext) {
    let story = Manuscript::open(cx, "🌙 Un arbol.", 1.);
    story.act(cx, |w, cx| w.press("left", cx));
    story.act(cx, |w, cx| w.press("shift-f10", cx));
    story.act(cx, |w, cx| {
        let choice = w.find_by_label("árbol");
        w.within("popup-menu")
            .click(choice.path().last().unwrap().clone(), cx);
    });
    story.check_saved(cx, "🌙 Un árbol.");
}

#[gpui_kit::test]
fn intentional_repetition_is_retained_only_where_requested(cx: &mut TestAppContext) {
    let story = Manuscript::open(cx, "Muy muy lejos. El el cielo.", 1.);
    story.act(cx, |w, cx| {
        w.press("ctrl-home", cx);
        w.press("f3", cx);
    });
    story.act(cx, |w, cx| {
        assert_eq!(w.find("issue-word").label(), Some("Palabra repetida · muy"));
        w.click("omit-issue", cx);
    });
    story.act(cx, |w, cx| {
        assert_eq!(w.find("issue-word").label(), Some("Palabra repetida · el"));
        w.press("enter", cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.find("review-done").visible());
        w.click("review-dictionary", cx);
    });
    story.act(cx, |w, cx| w.click("clear-ignored", cx));
    story.act(cx, |w, cx| {
        assert_eq!(w.find("issue-word").label(), Some("Palabra repetida · muy"));
        w.press("escape", cx);
    });
    story.check_saved(cx, "Muy muy lejos. El cielo.");
}

#[gpui_kit::test]
fn reviewing_is_available_at_double_scale(cx: &mut TestAppContext) {
    let story = Manuscript::open(cx, "El pajaro.", 2.);
    story.act(cx, |w, cx| w.press("f3", cx));
    story.act(cx, |w, cx| {
        assert!(w.find("close-review").visible());
        assert!(w.find("issue-word").visible());
        let header = w.find("close-review").bounds();
        assert!(header.right() <= w.viewport_size().width);
        assert!(header.bottom() <= w.viewport_size().height);
        w.press("enter", cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.find("review-done").visible());
        w.press("escape", cx);
    });
    story.act(cx, |w, _| assert!(w.try_find("proofreading").is_none()));
    story.check_saved(cx, "El pájaro.");
}

#[gpui_kit::test]
fn review_never_bypasses_a_locked_split_or_changes_views_behind_the_writer(
    cx: &mut TestAppContext,
) {
    let story = Manuscript::open(cx, "El arbol.", 1.);
    story.act(cx, |w, cx| {
        w.press("ctrl-alt-d", cx);
        w.render_frame(cx);
        w.within("second-pane").click("lock", cx);
        w.press("f3", cx);
    });
    story.act(cx, |w, _| {
        assert!(w.try_find("proofreading").is_none());
        assert_eq!(w.find("review-spelling").disabled(), Some(true));
    });
    story.check_saved(cx, "El arbol.");
}
