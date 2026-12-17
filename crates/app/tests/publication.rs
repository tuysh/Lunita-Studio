//! Compile directly from the editor with dirty text. Reopen the Word output
//! through the real importer, without relying on a desktop document viewer.
mod support;
use gpui_kit::{
    TestAppContext,
    test::{TestQueryExt, TestWindowExt},
};
use lunita_application::Library;
use support::Manuscript;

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
        assert!(w.find_by_label("Crear EPUB").visible());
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
