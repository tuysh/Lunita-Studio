//! Compile directly from the editor with dirty text. Reopen the Word output
//! through the real importer, without relying on a desktop document viewer.
use crate::support::Manuscript;
use gpui_kit::{
    TestAppContext,
    test::{TestQueryExt, TestWindowExt},
};
use lunita_application::Library;

#[gpui_kit::test]
fn publication_switches_formats_and_compiles_pending_changes(cx: &mut TestAppContext) {
    let story = Manuscript::open(cx, "Olas de diciembre 🌙.", 1.);
    story.act(cx, |w, cx| w.press("ctrl-shift-e", cx));
    story.act(cx, |w, cx| {
        assert!(w.find(("publish-row", 0usize)).visible());
        assert!(w.find_by_label("Autoría").visible());
        w.click("EPUB", cx);
    });
    story.act(cx, |w, cx| {
        assert!(
            w.find_by_label("Guardar en")
                .value()
                .unwrap()
                .ends_with(".epub")
        );
        assert_eq!(w.find("compile-book").label(), Some("Exportar"));
        assert_eq!(w.find("EPUB").selected(), Some(true));
        w.click("DOCX", cx);
    });
    story.act(cx, |w, cx| w.click("compile-book", cx));
    story.act(cx, |w, _| assert!(w.try_find("compile-book").is_none()));
    let dir = story.library.default_dir();
    let copy = story
        .library
        .import(
            &dir.join("La última marea.docx"),
            &dir.join("Intercambio.lun"),
        )
        .unwrap();
    let scene = copy
        .project
        .nodes()
        .find(|n| n.title == "El faro dormido")
        .unwrap();
    assert_eq!(
        copy.repository.load(scene.id).unwrap().text(),
        "Olas de diciembre 🌙."
    );
    story.check_saved(cx, "Olas de diciembre 🌙.");
}

#[gpui_kit::test]
fn publication_at_double_scale_keeps_a_reachable_format_selector_and_action(
    cx: &mut TestAppContext,
) {
    let story = Manuscript::open(cx, "El faro.", 2.);
    story.act(cx, |w, cx| w.press("ctrl-shift-e", cx));
    story.act(cx, |w, cx| {
        assert!(w.find("publish-format").visible());
        let action = w.find("compile-book").bounds();
        assert!(action.right() <= w.viewport_size().width);
        assert!(action.bottom() <= w.viewport_size().height);
        w.press("escape", cx);
    });
    story.check_saved(cx, "El faro.");
}

#[gpui_kit::test]
fn pdf_design_is_saved_with_the_story_before_compilation(cx: &mut TestAppContext) {
    let story = Manuscript::open(cx, "Vuelve al puerto.", 1.);
    story.act(cx, |w, cx| w.press("ctrl-shift-e", cx));
    story.act(cx, |w, cx| w.click("PDF", cx));
    story.act(cx, |w, cx| {
        assert!(
            w.find_by_label("Guardar en")
                .value()
                .unwrap()
                .ends_with(".pdf")
        );
        w.click("open-design", cx);
    });
    story.act(cx, |w, cx| {
        for key in [
            "pick-cover",
            "Fuente",
            "Interlineado",
            "Cabecera",
            "Pie de página",
            "sample-page",
            "save-design",
        ] {
            let bounds = w.find(key).bounds();
            assert!(
                bounds.bottom() <= w.viewport_size().height,
                "{key} {bounds:?}"
            );
        }
        w.click("indent", cx);
    });
    story.act(cx, |w, cx| w.click("save-design", cx));
    story.act(cx, |w, cx| {
        assert!(w.try_find("save-design").is_none());
        w.click("compile-book", cx);
    });
    story.check_saved(cx, "Vuelve al puerto.");
    let story_file = story.library.example().unwrap();
    assert!(!story_file.design.pages.indent);
    let file = std::fs::read(story.library.default_dir().join("La última marea.pdf")).unwrap();
    assert!(file.starts_with(b"%PDF-"));
}

#[gpui_kit::test]
fn export_from_toolbar_tracks_the_chosen_folder(cx: &mut TestAppContext) {
    let story = Manuscript::open(cx, "El puerto.", 1.);
    story.act(cx, |w, cx| w.click("export", cx));
    story.act(cx, |w, cx| {
        assert_eq!(w.find("DOCX").label(), Some("Word"));
        let field = w.find_by_label("Guardar en");
        w.within("publish-destination")
            .click(field.path().last().unwrap().clone(), cx);
        w.press("ctrl-a", cx);
        w.input("Revisiones/Julio.docx", cx);
    });
    story.act(cx, |w, cx| {
        assert_eq!(
            w.find("export-folder").label(),
            Some("Carpeta · Revisiones")
        );
        w.click("EPUB", cx);
    });
    story.act(cx, |w, cx| {
        assert_eq!(
            w.find_by_label("Guardar en").value(),
            Some("Revisiones/Julio.epub")
        );
        w.press("escape", cx);
    });
    story.check_saved(cx, "El puerto.");
}
