mod support;
use gpui_kit::{TestAppContext, test::TestWindowExt};
use lunita_application::{Library, Workspace};
use lunita_domain::{Id, Kind, Location};
use support::Manuscript;

#[gpui_kit::test]
fn aliases_open_the_same_dialogs_and_respect_the_assigned_keys(cx: &mut TestAppContext) {
    let story = Manuscript::with_setup(cx, "El puerto.", 1., |lib, prefs| {
        std::sync::Arc::make_mut(&mut prefs.shortcuts).insert("Progress".into(), "f10".into());
        lib.example().unwrap().path
    });
    story.act(cx, |w, cx| w.press("ctrl-shift-p", cx));
    story.act(cx, |w, cx| w.input("temporizador", cx));
    story.act(cx, |w, cx| {
        assert_eq!(
            w.find(("palette-item", 0usize)).label(),
            Some("Progreso de escritura · F10")
        );
        w.press("enter", cx);
    });
    story.act(cx, |_, _| {});
    story.act(cx, |w, cx| {
        assert!(w.find("daily-goal").visible());
        w.press("escape", cx);
    });
    story.act(cx, |w, cx| w.press("ctrl-shift-p", cx));
    story.act(cx, |w, cx| w.input("exportar a Word", cx));
    story.act(cx, |w, cx| w.click(("palette-item", 0usize), cx));
    story.act(cx, |_, _| {});
    story.act(cx, |w, cx| {
        assert!(w.find("compile-book").visible());
        w.press("escape", cx);
    });
    story.check_saved(cx, "El puerto.");
}

#[gpui_kit::test]
fn navigation_skips_trash_and_opens_the_right_scene_by_keyboard_at_double_scale(
    cx: &mut TestAppContext,
) {
    let story = Manuscript::with_setup(cx, "Inicio.", 2., |lib, _| {
        let mut b = lib
            .create(&lib.default_dir().join("Mar.lun"), "Mar")
            .unwrap();
        let mut book = Workspace::new(b.project, b.active, b.body);
        for (part, text) in [
            ("La isla", "Un día."),
            ("El puerto", "Dos días."),
            ("Lejos", "Mas."),
        ] {
            let folder = book.add(Id::MANUSCRIPT, Kind::Folder, part).unwrap();
            let scene = book.add(folder, Kind::Text, "El faro").unwrap();
            book.edit(scene, |d| d.insert(text, false));
            if part == "Lejos" {
                book.relocate(folder, Location::end(Id::TRASH)).unwrap();
            }
        }
        book.select(b.active).unwrap();
        b.repository.save(&book.pending()).unwrap();
        b.path
    });
    story.act(cx, |w, cx| w.press("ctrl-p", cx));
    story.act(cx, |w, cx| w.input("FARO", cx));
    story.act(cx, |w, cx| {
        assert_eq!(
            w.find(("palette-item", 0usize)).label(),
            Some("El faro · La isla")
        );
        assert!(w.try_find(("palette-item", 2usize)).is_none());
        w.press("down", cx);
        w.press("enter", cx);
    });
    story.act(cx, |_, _| {});
    story.act(cx, |w, cx| {
        w.press("ctrl-end", cx);
        w.input(" Nuevos.", cx);
        w.press("ctrl-shift-w", cx);
    });
    cx.run_until_parked();
    let b = story
        .library
        .open(&story.library.default_dir().join("Mar.lun"))
        .unwrap();
    assert_eq!(b.body.text(), "Dos días. Nuevos.");
}

#[gpui_kit::test]
fn empty_results_and_escape_leave_the_selection_alone_and_the_dictionary_opens_directly(
    cx: &mut TestAppContext,
) {
    let story = Manuscript::open(cx, "El mar.", 1.);
    story.act(cx, |w, cx| {
        w.press("ctrl-a", cx);
        w.press("ctrl-shift-p", cx);
    });
    story.act(cx, |w, cx| w.input("zxcvbnm", cx));
    story.act(cx, |w, cx| w.press("enter", cx));
    story.act(cx, |w, cx| {
        assert!(w.find("palette-empty").visible());
        w.press("escape", cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.find("selection-stats").visible());
        w.input("Luna.", cx);
        w.press("ctrl-shift-p", cx);
    });
    story.act(cx, |w, cx| w.input("diccionario", cx));
    story.act(cx, |w, cx| w.press("enter", cx));
    story.act(cx, |_, _| {});
    story.act(cx, |w, cx| {
        assert!(w.find("dictionary-add").visible());
        w.press("escape", cx);
    });
    story.check_saved(cx, "Luna.");
}
