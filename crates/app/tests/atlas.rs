//! Test the alternate view, not a second copy of the research document.
mod support;
use gpui_kit::{TestAppContext, test::TestWindowExt};
use lunita_application::Library;
use lunita_domain::{Category, Id};
use support::Manuscript;

#[gpui_kit::test]
fn a_character_created_from_the_editor_is_shared_with_research(cx: &mut TestAppContext) {
    let story = Manuscript::open(cx, "El viento volvió a soplar.", 1.);
    story.act(cx, |w, cx| w.press("ctrl-4", cx));
    story.act(cx, |w, cx| {
        assert_eq!(w.find("profile-name").label(), Some("Vera Solís"));
        w.click("atlas-new", cx);
    });
    story.act(cx, |w, cx| {
        w.input("Lía Medina", cx);
        w.press("tab", cx);
        w.input("Capitana", cx);
        w.click("link-current", cx);
    });
    story.act(cx, |w, cx| w.click("profile-save", cx));
    story.act(cx, |w, cx| {
        assert_eq!(w.find("profile-name").label(), Some("Lía Medina"));
        w.press("escape", cx);
    });
    story.check_saved(cx, "El viento volvió a soplar.");
    let book = story.library.example().unwrap();
    let p = &book.project;
    let person = p.nodes().find(|n| n.title == "Lía Medina").unwrap();
    assert_eq!(p.root(person.id), Some(Id::RESEARCH));
    assert_eq!(person.details.label, "Capitana");
    assert_eq!(
        p.profile(person.id).unwrap().category(),
        Category::Character
    );
    assert!(p.profiles_for(book.active).any(|i| i == person.id));
}

#[gpui_kit::test]
fn matrix_and_picker_can_add_and_remove_links_without_changing_the_scene(cx: &mut TestAppContext) {
    let mut ids = (0, 0, 0);
    let story = Manuscript::with_setup(cx, "El muelle.", 1., |lib, _| {
        let b = lib.example().unwrap();
        let item = |title: &str| {
            b.project
                .nodes()
                .find(|n| n.title == title)
                .unwrap()
                .id
                .get()
        };
        ids = (b.active.get(), item("Inés"), item("La casa azul"));
        b.path
    });
    let (active, ines, house) = ids;
    story.act(cx, |w, cx| w.press("f7", cx));
    story.act(cx, |w, cx| w.click("atlas-inspector", cx));
    story.act(cx, |w, cx| {
        assert!(w.try_find(("profile", ines)).is_none());
        w.click("atlas-map", cx);
    });
    story.act(cx, |w, cx| {
        w.click(
            gpui_kit::SharedString::from(format!("map-{active}-{ines}")),
            cx,
        )
    });
    story.act(cx, |w, cx| w.click(("column", ines), cx));
    story.act(cx, |w, cx| {
        assert_eq!(w.find("profile-name").label(), Some("Inés"));
        assert!(w.find(("appearance", active)).visible());
        w.click("atlas-link", cx);
    });
    story.act(cx, |w, cx| w.click(("link-scene", active), cx));
    story.act(cx, |w, cx| w.click(("link-scene", house), cx));
    story.act(cx, |w, cx| w.press("escape", cx));
    story.act(cx, |w, cx| {
        assert!(w.find(("appearance", house)).visible());
        assert!(w.try_find(("appearance", active)).is_none());
        w.press("ctrl-1", cx);
    });
    story.check_saved(cx, "El muelle.");
    let book = story.library.example().unwrap();
    let links = book.project.profile(Id::new(ines)).unwrap().scenes();
    assert!(!links.contains(&Id::new(active)));
    assert!(links.contains(&Id::new(house)));
}

#[gpui_kit::test]
fn zoomed_atlas_has_an_index_and_reachable_profile_action(cx: &mut TestAppContext) {
    let mut person = 0;
    let mut first = 0;
    let story = Manuscript::with_setup(cx, "La luz.", 2., |library, _| {
        let b = library.example().unwrap();
        let item = |title: &str| {
            b.project
                .nodes()
                .find(|n| n.title == title)
                .unwrap()
                .id
                .get()
        };
        person = item("Vera Solís");
        first = item("La carta");
        b.path
    });
    story.act(cx, |w, cx| w.press("ctrl-4", cx));
    story.act(cx, |w, cx| {
        assert!(w.find(("profile", person)).bounds().bottom() <= w.viewport_size().height);
        let bounds = w.find("atlas-new").bounds();
        assert!(bounds.right() <= w.viewport_size().width);
        w.click("atlas-new", cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.find("profile-save").bounds().bottom() <= w.viewport_size().height);
        w.press("escape", cx);
    });
    story.act(cx, |w, cx| w.click("atlas-map", cx));
    story.act(cx, |w, cx| {
        assert!(w.find(("map-scene", first)).bounds().bottom() <= w.viewport_size().height);
        assert!(w.find("map-next").bounds().right() <= w.viewport_size().width);
        w.click("map-next", cx);
    });
    story.act(cx, |w, cx| w.press("ctrl-1", cx));
    story.check_saved(cx, "La luz.");
}

#[gpui_kit::test]
fn reclassifying_keeps_the_research_body_and_links_are_visible_in_the_profile(
    cx: &mut TestAppContext,
) {
    let mut person = Id::RESEARCH;
    let story = Manuscript::with_setup(cx, "Mañana.", 1., |lib, _| {
        let b = lib.example().unwrap();
        person = b.project.nodes().find(|n| n.title == "Inés").unwrap().id;
        b.path
    });
    story.act(cx, |w, cx| w.press("ctrl-4", cx));
    story.act(cx, |w, cx| w.click(("shared-scenes", person.get()), cx));
    story.act(cx, |w, cx| {
        assert_eq!(w.find("profile-name").label(), Some("Inés"));
        w.click("profile-detach", cx);
    });
    story.act(cx, |w, cx| w.click("detach-confirm", cx));
    story.act(cx, |w, cx| {
        assert!(w.try_find(("profile", person.get())).is_none());
        w.click("atlas-existing", cx);
    });
    story.act(cx, |w, cx| w.click(("attach", person.get()), cx));
    story.act(cx, |w, cx| w.click(("profile-kind", 0usize), cx));
    story.act(cx, |w, cx| w.click("profile-save", cx));
    story.act(cx, |w, cx| {
        assert_eq!(w.find("profile-name").label(), Some("Inés"));
        w.click("open-research", cx);
    });
    story.act(cx, |w, cx| w.press("ctrl-shift-w", cx));
    cx.run_until_parked();
    let book = story.library.example().unwrap();
    let profile = book.project.profile(person).unwrap();
    assert!(profile.scenes().is_empty());
    assert_eq!(profile.category(), Category::Character);
    assert!(
        book.repository
            .load(person)
            .unwrap()
            .text()
            .starts_with("Tiene un puesto de café")
    );
}
