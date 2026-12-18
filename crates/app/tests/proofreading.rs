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
    let story = Manuscript::with_setup(cx, "🌙 El pajaro paso por el el arbol.", 1., |l, p| {
        p.inspector = true;
        l.example().unwrap().path
    });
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
    story.act(cx, |w, cx| w.click("typography", cx));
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
        let primary = w.find(("suggestion", 0usize)).bounds();
        assert!(primary.bottom() <= w.viewport_size().height);
        assert!(primary.right() <= w.viewport_size().width);
        assert!(primary.top() >= header.bottom());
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
    story.act(cx, |w, cx| w.click("typography", cx));
    story.act(cx, |w, cx| {
        assert!(w.try_find("proofreading").is_none());
        assert_eq!(w.find("review-spelling").disabled(), Some(true));
        w.press("escape", cx);
    });
    story.check_saved(cx, "El arbol.");
}

#[gpui_kit::test]
fn review_crosses_unloaded_scenes_and_undo_returns_to_the_right_one(cx: &mut TestAppContext) {
    use lunita_application::Workspace;
    use lunita_domain::{Id, Kind, Location};
    let mut ids = None;
    let story = Manuscript::with_setup(cx, "Un arbol.", 1., |lib, prefs| {
        prefs.spelling = false;
        prefs.inspector = false;
        let path = lib.default_dir().join("Ruta.lun");
        let mut opened = lib.create(&path, "La ruta").unwrap();
        let first = opened.active;
        let mut book = Workspace::new(opened.project, first, opened.body);
        let mut add = |parent, title, text: &str| {
            let id = book.add(parent, Kind::Text, title).unwrap();
            book.edit(id, |d| d.insert(text, false));
            id
        };
        add(Id::MANUSCRIPT, "Sin errores", "El gato.");
        let other = add(Id::MANUSCRIPT, "La noche", "Una cancion.");
        add(Id::RESEARCH, "Notas", "qeu");
        let removed = add(Id::MANUSCRIPT, "Retirada", "gramatica");
        book.relocate(removed, Location::end(Id::TRASH)).unwrap();
        opened.repository.save(&book.pending()).unwrap();
        ids = Some((first, other, path.clone()));
        path
    });
    story.act(cx, |w, cx| w.press("f3", cx));
    story.act(cx, |w, cx| {
        assert_eq!(
            w.find("issue-word").label(),
            Some("Palabra desconocida · arbol")
        );
        w.click("review-scope", cx);
        w.render_frame(cx);
        let item = w.find_by_label("Todo el manuscrito");
        w.within("popup-menu")
            .click(item.path().last().unwrap().clone(), cx);
    });
    story.act(cx, |w, cx| {
        assert_eq!(
            w.find("issue-word").label(),
            Some("Palabra desconocida · arbol")
        );
        w.press("enter", cx);
    });
    story.act(cx, |w, cx| {
        assert_eq!(
            w.find("issue-word").label(),
            Some("Palabra desconocida · cancion")
        );
        assert!(w.find("review-undo").visible());
        w.press("ctrl-z", cx);
    });
    story.act(cx, |w, cx| {
        assert_eq!(
            w.find("issue-word").label(),
            Some("Palabra desconocida · arbol")
        );
        w.press("ctrl-shift-z", cx);
    });
    story.act(cx, |w, cx| {
        assert_eq!(
            w.find("issue-word").label(),
            Some("Palabra desconocida · cancion")
        );
        w.click(("suggestion", 0usize), cx);
    });
    story.act(cx, |w, cx| {
        assert_eq!(
            w.find("review-done").label(),
            Some("Sin avisos pendientes en el manuscrito.")
        );
        w.press("escape", cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.try_find("history").is_none());
        w.press("ctrl-shift-w", cx);
    });
    cx.run_until_parked();
    let (first, other, path) = ids.unwrap();
    let saved = story.library.open(&path).unwrap();
    assert_eq!(saved.repository.load(first).unwrap().text(), "Un árbol.");
    assert_eq!(saved.repository.load(other).unwrap().text(), "Una canción.");
    assert!(!story.library.preferences().unwrap().inspector);
    assert!(!story.library.preferences().unwrap().spelling);
}

#[gpui_kit::test]
fn a_fast_keyboard_menu_rechecks_even_before_the_first_underline(cx: &mut TestAppContext) {
    let story = Manuscript::open(cx, "El ", 1.);
    story.act(cx, |w, cx| {
        w.input("arbol", cx);
        w.press("shift-f10", cx);
    });
    story.act(cx, |w, cx| {
        let item = w.find_by_label("árbol");
        w.within("popup-menu")
            .click(item.path().last().unwrap().clone(), cx);
    });
    story.check_saved(cx, "El árbol");
}

#[gpui_kit::test]
fn cancelling_a_scan_cannot_move_a_new_caret_or_capture_further_input(cx: &mut TestAppContext) {
    let source = format!("{}arbol.", "Una carta. ".repeat(25_000));
    let story = Manuscript::open(cx, &source, 1.);
    story.act(cx, |w, cx| {
        w.press("ctrl-home", cx);
        w.press("f3", cx);
        w.press("escape", cx);
        w.input("Vera. ", cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.try_find("proofreading").is_none());
        w.input("🌙 ", cx);
    });
    story.check_saved(cx, &format!("Vera. 🌙 {source}"));
}

#[gpui_kit::test]
fn the_dictionary_can_filter_add_and_recover_a_name_without_changing_the_prose(
    cx: &mut TestAppContext,
) {
    use lunita_application::Workspace;
    let story = Manuscript::with_setup(cx, "La luna.", 1., |lib, _| {
        let mut story = lib.example().unwrap();
        let mut book = Workspace::new(story.project, story.active, story.body);
        for ch in 'a'..='p' {
            book.learn_word(&format!("Atherlyon{ch}")).unwrap();
        }
        book.learn_word("Zéphira").unwrap();
        story.repository.save(&book.pending()).unwrap();
        story.path
    });
    story.act(cx, |w, cx| w.press("f3", cx));
    story.act(cx, |w, cx| w.click("review-dictionary", cx));
    story.act(cx, |w, cx| {
        assert_eq!(w.find("dictionary-total").label(), Some("17"));
        w.click("word-next", cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.find_by_label("Olvidar Zéphira").visible());
        let field = w.find_by_label("Buscar en el diccionario");
        w.click(field.path().last().unwrap().clone(), cx);
        w.input("E\u{301}PHI", cx);
    });
    story.act(cx, |w, cx| {
        assert_eq!(w.find("dictionary-total").label(), Some("1 de 17"));
        w.click(("forget-word", 0usize), cx);
    });
    story.act(cx, |w, cx| {
        assert_eq!(w.find("dictionary-total").label(), Some("0 de 16"));
        w.click("undo-forget", cx);
    });
    story.act(cx, |w, cx| {
        assert_eq!(w.find("dictionary-total").label(), Some("1 de 17"));
        w.click("dictionary-add", cx);
    });
    story.act(cx, |w, cx| {
        w.input("dos palabras", cx);
        w.press("enter", cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.find("accept").visible());
        w.press("ctrl-a", cx);
        w.input("Lúmira", cx);
        w.press("enter", cx);
    });
    story.act(cx, |w, _| {
        assert_eq!(w.find("dictionary-total").label(), Some("18"));
        assert!(w.find_by_label("Olvidar Lúmira").visible());
    });
    story.check_saved(cx, "La luna.");
    let saved = story.library.example().unwrap();
    assert!(saved.project.vocabulary().contains("Zéphira"));
    assert!(saved.project.vocabulary().contains("Lúmira"));
    assert_eq!(saved.project.vocabulary().words().len(), 18);
}

#[gpui_kit::test]
fn review_can_retry_an_unreadable_scene_opened_from_the_board(cx: &mut TestAppContext) {
    // Only the next scene has invalid style data. The project still opens,
    // and the cards view can navigate to it before the first body read.
    let mut damaged = None;
    let story = Manuscript::with_setup(cx, "El mar.", 1., |lib, _| {
        let opened = lib.example().unwrap();
        let second = opened
            .project
            .text_neighbors(opened.active, true)
            .next()
            .unwrap();
        let path = opened.path.clone();
        drop(opened);
        let db = rusqlite::Connection::open(&path).unwrap();
        db.execute("UPDATE bodies SET marks='?' WHERE id=?1", [second.get()])
            .unwrap();
        damaged = Some((path.clone(), second));
        path
    });
    story.act(cx, |w, cx| {
        w.press("ctrl-2", cx);
        w.press("right", cx);
        w.press("f3", cx);
    });
    story.act(cx, |w, _| {
        assert!(w.find("retry-review").visible());
        assert!(w.try_find("file-notice").is_none());
        assert!(w.try_find("reading").is_none());
        assert!(w.try_find("review-done").is_none());
    });
    let (path, id) = damaged.unwrap();
    rusqlite::Connection::open(path)
        .unwrap()
        .execute(
            "UPDATE bodies SET marks='[]', text='Una cancion.' WHERE id=?1",
            [id.get()],
        )
        .unwrap();
    story.act(cx, |w, cx| w.click("retry-review", cx));
    story.act(cx, |w, _| {
        assert_eq!(
            w.find("issue-word").label(),
            Some("Palabra desconocida · cancion")
        );
        assert!(w.try_find("retry-review").is_none());
    });
}
