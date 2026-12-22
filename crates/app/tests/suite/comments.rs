use crate::support::Manuscript;
use gpui_kit::{TestAppContext, test::TestWindowExt};
use lunita_application::Library;

#[gpui_kit::test]
fn writing_a_multiline_note_and_resolving_it_keeps_the_passage_selectable(cx: &mut TestAppContext) {
    let story = Manuscript::open(cx, "Isla 🌙.", 1.);
    story.act(cx, |w, cx| {
        w.press("ctrl-home", cx);
        for _ in 0..4 {
            w.press("shift-right", cx);
        }
    });
    story.act(cx, |w, cx| w.click("comment-selection", cx));
    story.act(cx, |w, cx| {
        w.input("Revisar.", cx);
        w.press("enter", cx);
        w.input("Añadir el nombre.", cx);
        w.press("ctrl-enter", cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.try_find("comment-save").is_none());
        w.press("ctrl-home", cx);
        w.input("Una ", cx);
        w.press("ctrl-shift-m", cx);
    });
    story.act(cx, |w, cx| {
        assert!(
            w.find(("comment", 0usize))
                .label()
                .unwrap()
                .contains("Revisar. Añadir el nombre.")
        );
        w.click(("resolve-comment", 0usize), cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.find("comments-empty").visible());
        w.click("comments-resolved", cx);
    });
    story.act(cx, |w, cx| w.click(("comment", 0usize), cx));
    story.act(cx, |w, cx| {
        assert!(
            w.find("selection-stats")
                .label()
                .unwrap()
                .contains("4 caracteres")
        );
        w.input("playa", cx);
    });
    story.check_saved(cx, "Una playa 🌙.");
    let b = story.library.example().unwrap();
    let notes = b.project.comments(b.active).unwrap();
    let n = &notes.all()[0];
    assert_eq!(n.note(), "Revisar.\nAñadir el nombre.");
    assert!(n.resolved());
    assert_eq!(n.excerpt(), "Isla");
    assert_eq!(n.range(), Some(4..9));
}

#[gpui_kit::test]
fn a_detached_comment_survives_delete_cancel_then_links_to_the_new_selection(
    cx: &mut TestAppContext,
) {
    let story = Manuscript::open(cx, "Una plaza.", 2.);
    story.act(cx, |w, cx| {
        w.press("ctrl-a", cx);
        w.press("ctrl-alt-m", cx);
    });
    story.act(cx, |w, cx| {
        w.input("Luz de noche.", cx);
        w.click("comment-save", cx);
    });
    story.act(cx, |w, cx| {
        w.press("backspace", cx);
        w.input("Otra.", cx);
        w.press("ctrl-a", cx);
        w.press("ctrl-shift-m", cx);
    });
    story.act(cx, |w, cx| w.click(("delete-comment", 0usize), cx));
    story.act(cx, |w, cx| w.click("comment-back", cx));
    story.act(cx, |w, cx| w.click(("link-comment", 0usize), cx));
    story.act(cx, |w, cx| w.click(("edit-comment", 0usize), cx));
    story.act(cx, |w, cx| {
        w.press("ctrl-a", cx);
        w.input("Mañana", cx);
        w.click("comment-save", cx);
    });
    story.act(cx, |w, cx| w.press("escape", cx));
    story.check_saved(cx, "Otra.");
    let b = story.library.example().unwrap();
    let n = &b.project.comments(b.active).unwrap().all()[0];
    assert_eq!(n.note(), "Mañana");
    assert_eq!(n.excerpt(), "Otra.");
    assert_eq!(n.range(), Some(0..5));
}

#[gpui_kit::test]
fn the_project_list_can_visit_an_unloaded_scene_and_trash_is_excluded(cx: &mut TestAppContext) {
    use lunita_domain::{Id, Kind, Location};
    let story = Manuscript::with_setup(cx, "Inicio.", 1., |lib, _| {
        let mut b = lib
            .create(&lib.default_dir().join("Isla.lun"), "Isla")
            .unwrap();
        let scene = b.active;
        let mut w = lunita_application::Workspace::new(b.project, scene, b.body);
        let second = w.add(Id::MANUSCRIPT, Kind::Text, "Muelle").unwrap();
        w.edit(second, |d| d.insert("Faro del sur.", false));
        w.comment(second, 9..12, "¿Qué rumbo?").unwrap();
        let deleted = w.add(Id::MANUSCRIPT, Kind::Text, "Descartada").unwrap();
        w.edit(deleted, |d| d.insert("Papelera.", false));
        w.comment(deleted, 0..8, "Oculto").unwrap();
        w.relocate(deleted, Location::end(Id::TRASH)).unwrap();
        w.select(scene).unwrap();
        b.repository.save(&w.pending()).unwrap();
        b.path
    });
    story.act(cx, |w, cx| w.press("ctrl-shift-m", cx));
    story.act(cx, |w, cx| w.click("comments-project", cx));
    story.act(cx, |w, cx| {
        assert!(w.try_find(("comment", 1usize)).is_none());
        assert_eq!(
            w.find(("comment", 0usize)).label(),
            Some("Muelle · ¿Qué rumbo?")
        );
        w.click(("comment", 0usize), cx);
    });
    story.act(cx, |_, _| {});
    story.act(cx, |w, cx| {
        assert!(
            w.find("selection-stats")
                .label()
                .unwrap()
                .contains("3 caracteres")
        );
        w.input("norte", cx);
        w.press("ctrl-shift-m", cx);
    });
    story.act(cx, |w, cx| w.click(("delete-comment", 0usize), cx));
    story.act(cx, |w, cx| w.click("comment-remove", cx));
    story.act(cx, |w, cx| {
        assert!(w.find("comments-empty").visible());
        w.press("escape", cx);
    });
    story.act(cx, |w, cx| w.press("ctrl-shift-w", cx));
    cx.run_until_parked();
    let b = story
        .library
        .open(&story.library.default_dir().join("Isla.lun"))
        .unwrap();
    assert_eq!(b.body.text(), "Faro del norte.");
    assert!(b.project.comments(b.active).is_none());
}

#[gpui_kit::test]
fn cursor_note_precedes_earlier_passages_and_search_finds_the_quote(cx: &mut TestAppContext) {
    use gpui_kit::test::TestQueryExt;
    use lunita_domain::{Id, Kind};
    let story = Manuscript::with_setup(cx, "Primera.", 1., |lib, _| {
        let mut b = lib
            .create(&lib.default_dir().join("Luz.lun"), "Luz")
            .unwrap();
        let mut w = lunita_application::Workspace::new(b.project, b.active, b.body);
        let scene = w.add(Id::MANUSCRIPT, Kind::Text, "Regreso").unwrap();
        w.edit(scene, |d| d.insert("Un día de verano.", false));
        for (range, text) in [
            (0..2, "Otra entrada"),
            (3..6, "Revisar la fecha"),
            (7..9, "Enlace"),
            (0..6, "Falta un lugar"),
            (10..16, "Cambiar la estación"),
        ] {
            w.comment(scene, range, text).unwrap();
        }
        w.select(b.active).unwrap();
        b.repository.save(&w.pending()).unwrap();
        b.path
    });
    story.act(cx, |w, cx| w.press("ctrl-p", cx));
    story.act(cx, |w, cx| w.input("regreso", cx));
    story.act(cx, |w, cx| w.press("enter", cx));
    story.act(cx, |_, _| {});
    story.act(cx, |w, cx| {
        w.press("ctrl-end", cx);
        w.press("left", cx);
        w.press("left", cx);
        w.press("ctrl-shift-m", cx);
    });
    story.act(cx, |w, cx| {
        assert_eq!(
            w.find(("comment", 0usize)).label(),
            Some("Regreso · Cambiar la estación")
        );
        let field = w.find_by_label("Buscar comentarios");
        w.within("dialog")
            .click(field.path().last().unwrap().clone(), cx);
        w.input("DIA", cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.find(("comment", 1usize)).visible());
        assert!(w.try_find(("comment", 2usize)).is_none());
        w.press("ctrl-a", cx);
        w.input("fecha", cx);
    });
    story.act(cx, |w, cx| w.press("enter", cx));
    story.act(cx, |w, cx| {
        assert!(
            w.find("selection-stats")
                .label()
                .unwrap()
                .contains("3 caracteres")
        );
        w.input("fin", cx);
        w.press("ctrl-shift-w", cx);
    });
    cx.run_until_parked();
    let b = story
        .library
        .open(&story.library.default_dir().join("Luz.lun"))
        .unwrap();
    assert_eq!(b.body.text(), "Un fin de verano.");
}

#[gpui_kit::test]
fn inspector_review_follows_the_passage_and_preserves_reopened_comments(cx: &mut TestAppContext) {
    let story = Manuscript::open(cx, "Luna llena.", 1.);
    story.act(cx, |w, cx| {
        w.press("ctrl-a", cx);
        w.press("f7", cx);
    });
    story.act(cx, |w, cx| w.click("inspector-add-comment", cx));
    story.act(cx, |w, cx| {
        w.input("Comprobar la fecha.", cx);
        w.press("ctrl-enter", cx);
    });
    story.act(cx, |w, cx| {
        w.press("ctrl-home", cx);
        assert!(
            w.find(("scene-comment", 1u64))
                .label()
                .unwrap()
                .contains("Comprobar la fecha.")
        );
        w.click(("scene-comment", 1u64), cx);
    });
    story.act(cx, |w, cx| {
        assert!(
            w.find("selection-stats")
                .label()
                .unwrap()
                .contains("11 caracteres")
        );
        w.click(("scene-resolve", 1u64), cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.try_find(("scene-comment", 1u64)).is_none());
        w.click("scene-resolved", cx);
    });
    story.act(cx, |w, cx| w.click(("scene-resolve", 1u64), cx));
    story.act(cx, |w, cx| w.click("scene-pending", cx));
    story.act(cx, |w, _| {
        assert!(w.find(("scene-comment", 1u64)).visible())
    });
    story.check_saved(cx, "Luna llena.");
    let b = story.library.example().unwrap();
    let n = &b.project.comments(b.active).unwrap().all()[0];
    assert!(!n.resolved());
    assert_eq!(n.excerpt(), "Luna llena.");
}

#[gpui_kit::test]
fn expanding_and_folding_inspector_fields_preserves_both_texts(cx: &mut TestAppContext) {
    let story = Manuscript::open(cx, "Isla.", 1.);
    story.act(cx, |w, cx| w.press("f7", cx));
    story.act(cx, |w, cx| w.click(("enlarge-section", 0usize), cx));
    story.act(cx, |w, cx| {
        assert!(w.try_find("goal").is_none());
        w.press("ctrl-a", cx);
        w.input("Vera vuelve.", cx);
        w.click(("enlarge-section", 0usize), cx);
    });
    story.act(cx, |w, cx| w.click("notes", cx));
    story.act(cx, |w, cx| w.click(("enlarge-section", 1usize), cx));
    story.act(cx, |w, cx| {
        w.press("ctrl-a", cx);
        w.input("Consultar el mapa.", cx);
        w.click("notes", cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.find("goal").visible());
        w.click("inspector-export", cx);
    });
    story.act(cx, |w, cx| w.click("include", cx));
    story.check_saved(cx, "Isla.");
    let b = story.library.example().unwrap();
    let d = &b.project.node(b.active).unwrap().details;
    assert_eq!(d.notes, "Consultar el mapa.");
    assert_eq!(d.synopsis, "Vera vuelve.");
    assert!(!d.compile);
}
