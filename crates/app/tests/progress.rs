mod support;
use gpui_kit::{TestAppContext, test::TestWindowExt};
use lunita_application::Library;
use std::time::Duration;
use support::Manuscript;

#[gpui_kit::test]
fn a_daily_goal_survives_closing_and_history_can_page_back_and_forward(cx: &mut TestAppContext) {
    let story = Manuscript::with_setup(cx, "Tres palabras nuevas.", 1., |lib, _| {
        let mut b = lib
            .create(&lib.default_dir().join("Noche.lun"), "Noche")
            .unwrap();
        let mut w = lunita_application::Workspace::new(b.project, b.active, b.body);
        w.edit_on(
            b.active,
            || lunita_domain::Day::constant(2021, 3, 31),
            |d| d.insert("Una noche.", false),
        );
        b.repository.save(&w.pending()).unwrap();
        b.path
    });
    story.act(cx, |w, cx| w.press("ctrl-5", cx));
    story.act(cx, |w, cx| {
        assert_eq!(w.find("words-today").label(), Some("+1"));
        assert_eq!(w.find("words-week").label(), Some("+1"));
        w.click("daily-goal", cx);
    });
    story.act(cx, |w, cx| {
        w.press("ctrl-a", cx);
        w.input("300", cx);
        w.press("enter", cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.find("daily-goal").label().unwrap().contains("300"));
        w.click("progress-prev", cx);
    });
    story.act(cx, |w, cx| w.click("progress-now", cx));
    story.act(cx, |w, cx| w.press("escape", cx));
    story.act(cx, |w, cx| w.press("ctrl-shift-w", cx));
    cx.run_until_parked();
    let b = story
        .library
        .open(&story.library.default_dir().join("Noche.lun"))
        .unwrap();
    assert_eq!(b.project.progress().goal(), 300);
    assert_eq!(b.project.progress().days().count(), 2);
    assert_eq!(b.body.text(), "Tres palabras nuevas.");
}
#[gpui_kit::test]
fn starting_pausing_and_finishing_a_session_preserves_caret_and_prose(cx: &mut TestAppContext) {
    let story = Manuscript::open(cx, "Mar.", 1.);
    story.act(cx, |w, cx| w.click("daily-progress", cx));
    story.act(cx, |w, cx| w.click("custom-duration", cx));
    story.act(cx, |w, cx| {
        w.press("ctrl-a", cx);
        w.input("1", cx);
        w.press("enter", cx);
    });
    story.act(cx, |w, cx| w.click("sprint-start", cx));
    story.act(cx, |w, cx| {
        assert!(w.find("sprint-clock").visible());
        w.input(" Un barco.", cx);
        w.press("ctrl-5", cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.find("sprint-result").label().unwrap().contains("+2"));
        w.click("sprint-pause", cx);
    });
    story.act(cx, |w, cx| w.press("escape", cx));
    cx.executor().advance_clock(Duration::from_secs(80));
    story.act(cx, |w, cx| {
        w.input(" Sal.", cx);
        w.press("ctrl-5", cx);
    });
    story.act(cx, |w, cx| {
        assert!(
            w.find("sprint-title")
                .label()
                .unwrap()
                .starts_with("En pausa")
        );
        w.click("sprint-pause", cx);
    });
    story.act(cx, |w, cx| w.input(" Bruma.", cx));
    cx.executor().advance_clock(Duration::from_secs(61));
    story.act(cx, |w, cx| {
        w.input(" Aire.", cx);
        w.press("ctrl-5", cx);
    });
    story.act(cx, |w, cx| {
        assert_eq!(w.find("sprint-title").label(), Some("Última sesión"));
        assert_eq!(
            w.find("sprint-result").label(),
            Some("01:00 · +3 palabras netas")
        );
        w.press("escape", cx);
    });
    story.check_saved(cx, "Mar. Un barco. Sal. Bruma. Aire.");
}
