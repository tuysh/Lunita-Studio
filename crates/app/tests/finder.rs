//! Native keyboard navigation, editing and saving through the real file adapter.
use gpui_kit::{
    App, AppContext, Context, TestAppContext, Window, WindowHandle,
    base::Root,
    px, size,
    test::{TestQueryExt, TestWindowExt},
};
use lunita_application::{Library, Preferences};
use lunita_storage::LocalLibrary;
use lunita_ui::Desktop;
use std::{sync::Arc, time::Duration};

struct Manuscript {
    window: WindowHandle<Root>,
    library: Arc<LocalLibrary>,
    _files: tempfile::TempDir,
}

impl Manuscript {
    fn new(cx: &mut TestAppContext, text: &str) -> Self {
        Self::sized(cx, text, 1.)
    }
    fn sized(cx: &mut TestAppContext, text: &str, scale: f32) -> Self {
        let files = tempfile::tempdir().unwrap();
        let library = Arc::new(LocalLibrary::new(
            files.path().join("config"),
            files.path().join("data"),
            files.path().into(),
        ));
        let mut prefs = Preferences::default();
        prefs.reduced_motion = true;
        prefs.scale = scale;
        library.save_preferences(&prefs).unwrap();
        let path = library.example().unwrap().path;
        cx.update(gpui_kit::init);
        let local = Arc::clone(&library);
        let dims = if scale > 1. {
            size(px(700.), px(460.))
        } else {
            size(px(1260.), px(800.))
        };
        let window = cx.open_window(dims, |w, cx: &mut Context<Root>| {
            let desktop = Desktop::open(
                local,
                lunita_proofreading::Spanish::shared(),
                Some(path),
                w,
                cx,
            );
            Root::new(desktop, w, cx)
        });
        let this = Self {
            window,
            library,
            _files: files,
        };
        this.act(cx, |w, cx| {
            w.press("ctrl-a", cx);
            cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text.into()));
            w.press("ctrl-v", cx);
            w.press("ctrl-h", cx);
        });
        this
    }

    fn act(&self, cx: &mut TestAppContext, f: impl FnOnce(&mut Window, &mut App)) {
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(300));
        cx.run_until_parked();
        cx.update_window(self.window.into(), |_, w, cx| {
            w.simulate_next_frame(cx);
            w.render_frame(cx);
            f(w, cx);
        })
        .unwrap();
    }

    fn check_saved(&self, cx: &mut TestAppContext, expected: &str) {
        self.act(cx, |w, cx| w.press("ctrl-shift-w", cx));
        cx.run_until_parked();
        assert_eq!(self.library.example().unwrap().body.text(), expected);
    }
}

#[gpui_kit::test]
fn replacing_keeps_both_fields_and_advances_through_only_original_matches(cx: &mut TestAppContext) {
    let story = Manuscript::new(cx, "mar MAR marea mar mar");
    story.act(cx, |w, cx| w.input("mar", cx));
    story.act(cx, |w, cx| {
        assert_eq!(w.find("find-status").label(), Some("1 de 5"));
        w.click("whole-word", cx);
    });
    story.act(cx, |w, cx| {
        assert_eq!(w.find("find-status").label(), Some("1 de 4"));
        w.click("match-case", cx);
    });
    story.act(cx, |w, cx| {
        assert_eq!(w.find("find-status").label(), Some("1 de 3"));
        w.press("down", cx);
        assert_eq!(w.find(("result", 1usize)).selected(), Some(true));
        w.press("up", cx);
        assert_eq!(w.find(("result", 0usize)).selected(), Some(true));
        w.click(("result", 1usize), cx);
        w.input("mar azul", cx);
        w.click("replace", cx);
        w.render_frame(cx);
        assert_eq!(w.find("find-status").label(), Some("2 de 2"));
        assert_eq!(w.find_by_label("Buscar").value(), Some("mar"));
        assert_eq!(w.find_by_label("Sustituir por").value(), Some("mar azul"));
        w.press("enter", cx);
        assert_eq!(w.find("find-status").label(), Some("1 de 1"));
        w.press("ctrl-enter", cx);
        assert_eq!(w.find("replace").disabled(), Some(true));
        assert_eq!(w.find("replace-all").disabled(), Some(true));
        w.click("replace-undo", cx);
        assert_eq!(w.find("find-status").label(), Some("1 de 1"));
        w.press("escape", cx);
    });
    story.check_saved(cx, "mar MAR marea mar azul mar azul");
}

#[gpui_kit::test]
fn replace_all_includes_results_beyond_the_list_and_is_one_undo_step(cx: &mut TestAppContext) {
    let text = "mar y espuma ".repeat(720);
    let story = Manuscript::new(cx, &text);
    story.act(cx, |w, cx| w.input("mar", cx));
    story.act(cx, |w, cx| {
        assert_eq!(w.find("find-status").label(), Some("1 de 720"));
        w.press("tab", cx);
        w.input("marea", cx);
        w.click("replace-all", cx);
    });
    story.act(cx, |w, cx| {
        assert_eq!(w.find("replace-all").disabled(), Some(true));
        assert_eq!(
            w.find("find-status").label(),
            Some("720 coincidencias revisadas")
        );
        w.click("replace-undo", cx);
        assert_eq!(w.find("find-status").label(), Some("1 de 720"));
        w.click("replace-all", cx);
    });
    story.act(cx, |w, cx| {
        assert_eq!(w.find("replace").disabled(), Some(true));
        w.press("escape", cx);
    });
    story.act(cx, |w, cx| w.press("ctrl-z", cx));
    story.check_saved(cx, &text);
}

#[gpui_kit::test]
fn regex_is_opt_in_and_bad_captures_cannot_delete_a_match(cx: &mut TestAppContext) {
    let story = Manuscript::new(cx, "Vera (12) y Vera (3)");
    story.act(cx, |w, cx| w.input("(", cx));
    story.act(cx, |w, cx| {
        assert_eq!(w.find("find-status").label(), Some("1 de 2"));
        w.click("regex", cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.find("find-error").label().unwrap().contains("no válida"));
        assert_eq!(w.find("replace-all").disabled(), Some(true));
        w.press("ctrl-a", cx);
        w.input(r"Vera \((\d+)\)", cx);
    });
    story.act(cx, |w, cx| {
        assert_eq!(w.find("find-status").label(), Some("1 de 2"));
        w.press("enter", cx);
        w.input("Vera $2", cx);
        w.click("replace-all", cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.find("find-error").label().unwrap().contains("grupo"));
        assert!(w.try_find("replace-undo").is_none());
        w.press("ctrl-a", cx);
        w.input("Vera $1", cx);
    });
    story.act(cx, |w, cx| {
        assert_eq!(w.find_by_label("Sustituir por").value(), Some("Vera $1"));
        assert!(w.try_find("find-error").is_none());
        w.click("replace-all", cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.try_find("find-error").is_none());
        w.press("escape", cx);
    });
    story.check_saved(cx, "Vera 12 y Vera 3");
}

#[gpui_kit::test]
fn a_locked_split_blocks_both_buttons_and_the_keyboard(cx: &mut TestAppContext) {
    let story = Manuscript::new(cx, "Vera y Vera");
    story.act(cx, |w, cx| w.press("escape", cx));
    story.act(cx, |w, cx| {
        w.press("ctrl-alt-d", cx);
        w.render_frame(cx);
        w.within("second-pane").click("lock", cx);
        w.press("ctrl-h", cx);
    });
    story.act(cx, |w, cx| w.input("Vera", cx));
    story.act(cx, |w, cx| {
        assert_eq!(w.find("replace").disabled(), Some(true));
        assert_eq!(w.find("replace-all").disabled(), Some(true));
        assert!(
            w.find("find-status")
                .label()
                .unwrap()
                .contains("Solo lectura")
        );
        w.press("ctrl-enter", cx);
        assert!(w.try_find("replace-undo").is_none());
        w.press("escape", cx);
    });
    story.check_saved(cx, "Vera y Vera");
}

#[gpui_kit::test]
fn the_smallest_window_at_double_scale_keeps_the_selected_word_and_actions(
    cx: &mut TestAppContext,
) {
    let story = Manuscript::sized(
        cx,
        "Llegó a la playa al atardecer y encontró una brújula bajo la arena.",
        2.,
    );
    story.act(cx, |w, cx| {
        w.click("regex", cx);
        w.input("(", cx);
    });
    story.act(cx, |w, cx| {
        let issue = w.find("find-error").bounds();
        assert!(issue.left() >= px(0.) && issue.right() <= w.viewport_size().width);
        assert!(issue.bottom() <= w.find("replace-all").bounds().top());
        assert!(issue.top() >= w.find("find-status").bounds().bottom());
        w.press("ctrl-a", cx);
        w.input("brújula", cx);
    });
    story.act(cx, |w, cx| {
        let result = w.find(("result", 0usize));
        assert!(result.label().unwrap().contains("brújula"));
        for id in [
            "match-case",
            "whole-word",
            "regex",
            "replace",
            "replace-all",
        ] {
            let button = w.find(id);
            assert!(button.visible());
            assert!(button.bounds().bottom() <= w.viewport_size().height);
            assert!(button.bounds().right() <= w.viewport_size().width);
        }
        w.press("tab", cx);
        w.input("llave", cx);
        w.click("replace-all", cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.find("replace-undo").visible());
        w.press("escape", cx);
    });
    story.check_saved(
        cx,
        "Llegó a la playa al atardecer y encontró una llave bajo la arena.",
    );
}

#[gpui_kit::test]
fn opening_a_scene_hit_selects_the_exact_unicode_range_without_replacing(cx: &mut TestAppContext) {
    let story = Manuscript::new(cx, "Río 🌙 mar marea MAR");
    story.act(cx, |w, cx| {
        w.click("Escena", cx);
        w.input("mar", cx);
        w.click("whole-word", cx);
    });
    story.act(cx, |w, cx| {
        assert_eq!(w.find("find-status").label(), Some("1 de 2"));
        assert!(w.try_find("replace-all").is_none());
        w.press("down", cx);
        w.press("enter", cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.try_find("find-status").is_none());
        w.input("SOL", cx);
    });
    story.check_saved(cx, "Río 🌙 mar marea SOL");
}
