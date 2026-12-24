//! Production keyboard and pointer paths through the uncluttered page.
use crate::support::Manuscript;
use gpui_kit::{
    AppContext, TestAppContext,
    test::{TestQueryExt, TestWindowExt},
};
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
            "image",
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
    in_settings(cx, |w, cx| {
        assert_eq!(w.find("pref-bar").checked(), Some(true));
        w.click("pref-bar", cx);
        w.render_frame(cx);
        assert_eq!(w.find("pref-bar").checked(), Some(false));
        w.click("settings-done", cx);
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

fn in_settings(cx: &mut TestAppContext, f: impl FnOnce(&mut gpui_kit::Window, &mut gpui_kit::App)) {
    cx.run_until_parked();
    let windows = cx.windows();
    assert_eq!(windows.len(), 2);
    let settings = windows
        .into_iter()
        .find(|window| {
            window
                .update(cx, |_, w, cx| {
                    w.simulate_next_frame(cx);
                    w.render_frame(cx);
                    w.try_find("settings-window").is_some()
                })
                .unwrap()
        })
        .expect("a separate settings window");
    cx.update_window(settings, |_, w, cx| f(w, cx)).unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn settings_keep_the_story_and_preferences_when_switching_sections(cx: &mut TestAppContext) {
    let story = Manuscript::open(cx, "Una historia.", 1.);
    story.act(cx, |w, cx| w.press("ctrl-,", cx));
    in_settings(cx, |w, cx| {
        w.click("pref-dark", cx);
        w.render_frame(cx);
        assert_eq!(w.find("pref-dark").checked(), Some(true));
        w.click(("settings-section", 1usize), cx);
        w.render_frame(cx);
        assert!(w.try_find("pref-dark").is_none());
        w.click("pref-typewriter", cx);
        w.click(("settings-section", 2usize), cx);
        w.render_frame(cx);
        w.click("pref-auto", cx);
        w.click(("settings-section", 3usize), cx);
        w.render_frame(cx);
        w.click("pref-backups", cx);
        w.click(("settings-section", 4usize), cx);
        w.render_frame(cx);
        assert!(w.find("pref-keys").visible());
        w.press("escape", cx);
    });
    assert_eq!(cx.windows().len(), 1);
    let prefs = story.library.preferences().unwrap();
    assert!(prefs.dark && prefs.autocorrect && prefs.typewriter && !prefs.backups);
    story.act(cx, |w, cx| w.click("settings", cx));
    in_settings(cx, |w, cx| {
        assert_eq!(w.find("pref-dark").checked(), Some(true));
        w.click(("settings-section", 3usize), cx);
        w.render_frame(cx);
        w.click("pref-archive", cx);
    });
    story.act(cx, |w, cx| {
        assert_eq!(w.find("automatic-backups").checked(), Some(false));
        w.press("escape", cx);
    });
    story.check_saved(cx, "Una historia.");
}

#[gpui_kit::test]
fn settings_keep_zoom_and_close_reachable_at_double_scale(cx: &mut TestAppContext) {
    use gpui_kit::{ScrollDelta, point, px};
    let story = Manuscript::open(cx, "Otra historia.", 2.);
    story.act(cx, |w, cx| w.click("settings", cx));
    in_settings(cx, |w, cx| {
        assert!(w.find("settings-sections").visible());
        assert!(w.find("settings-done").visible());
        w.scroll(
            "pref-dark",
            ScrollDelta::Pixels(point(px(0.), px(-1500.))),
            cx,
        );
        w.render_frame(cx);
        assert!(w.find("pref-scale").visible());
        w.click("pref-scale", cx);
        w.render_frame(cx);
        let menu = w.find("popup-menu").bounds();
        assert!(menu.top() >= px(0.) && menu.bottom() <= w.viewport_size().height);
        w.scroll(
            "popup-menu",
            ScrollDelta::Pixels(point(px(0.), px(-1200.))),
            cx,
        );
        w.render_frame(cx);
        assert!(w.find_by_label("200 %").visible());
        w.press("escape", cx);
        w.render_frame(cx);
        assert!(w.find("settings-done").visible());
        w.click("settings-done", cx);
    });
    assert_eq!(cx.windows().len(), 1);
}

#[gpui_kit::test]
fn insert_picture_through_format_menu_and_reopen(cx: &mut TestAppContext) {
    let story = Manuscript::open(cx, "Mar", 1.);
    story.act(cx, |w, cx| w.click("typography", cx));
    story.act(cx, |w, cx| w.click("image", cx));
    cx.run_until_parked();
    assert!(cx.did_prompt_for_paths());
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui/assets/nocturno.jpg");
    cx.simulate_path_prompt_response(|_| Some(vec![source]));
    story.act(cx, |w, cx| {
        w.press("ctrl-z", cx);
        w.press("ctrl-shift-z", cx);
        w.press("ctrl-end", cx);
        w.press("left", cx);
        w.press("shift-left", cx);
    });
    for button in [
        "picture-smaller",
        "text-align-start",
        "picture-larger",
        "picture-width",
        "text-align-center",
        "picture-smaller",
        "text-align-end",
    ] {
        story.act(cx, |w, cx| {
            assert!(w.find("picture-tools").visible());
            w.click(button, cx);
        });
    }
    story.act(cx, |w, cx| {
        w.press("ctrl-a", cx);
        w.press("ctrl-x", cx);
        w.press("ctrl-v", cx);
    });
    story.check_saved(cx, "Mar\n\u{fffc}\n");
    let body = story.library.example().unwrap().body;
    assert_eq!(body.pictures().len(), 1);
    let layout = body.pictures()[&4].layout;
    assert!(layout.width().is_some_and(|w| w < 100));
    assert_eq!(layout.alignment, lunita_domain::PictureAlignment::Right);
    assert_eq!(body.words(), 1);
}

#[gpui_kit::test]
fn cancelling_the_picture_picker_then_dropping_a_file_preserves_prose(cx: &mut TestAppContext) {
    use gpui_kit::{ExternalPaths, FileDropEvent, InputEvent, point, px};
    let story = Manuscript::open(cx, "Mar", 1.);
    story.act(cx, |w, cx| w.click("typography", cx));
    story.act(cx, |w, cx| w.click("image", cx));
    cx.run_until_parked();
    cx.simulate_path_prompt_response(|_| None);
    story.act(cx, |w, cx| {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui/assets/nocturno.jpg");
        let position = point(px(720.), px(310.));
        let paths = ExternalPaths([path].into_iter().collect());
        w.dispatch_event(
            FileDropEvent::Entered { position, paths }.to_platform_input(),
            cx,
        );
        w.dispatch_event(FileDropEvent::Submit { position }.to_platform_input(), cx);
    });
    story.check_saved(cx, "Mar\n\u{fffc}\n");
    assert_eq!(story.library.example().unwrap().body.pictures().len(), 1);
}
