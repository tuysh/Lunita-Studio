//! Through the production composition boundary: a real file and native UI events.
use gpui_kit::{
    AppContext, Context, TestAppContext,
    base::Root,
    px, size,
    test::{TestQueryExt, TestWindowExt},
};
use lunita_application::Library;
use lunita_storage::LocalLibrary;
use lunita_ui::Desktop;
use std::sync::Arc;

fn select_view(w: &mut gpui_kit::Window, cx: &mut gpui_kit::App, label: &str) {
    w.click("view", cx);
    w.render_frame(cx);
    let choice = w.find_by_label(label);
    assert!(choice.visible());
    w.within("popup-menu")
        .click(choice.path().last().unwrap().clone(), cx);
    w.render_frame(cx);
}

#[gpui_kit::test]
fn switch_views_split_and_return_from_focus(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let library = Arc::new(LocalLibrary::new(
        folder.path().join("config"),
        folder.path().join("data"),
        folder.path().into(),
    ));
    let path = library.example().unwrap().path;
    cx.update(gpui_kit::init);
    let window = cx.open_window(size(px(1440.), px(900.)), |w, cx: &mut Context<Root>| {
        let desktop = Desktop::open(
            library,
            lunita_proofreading::Spanish::shared(),
            Some(path),
            w,
            cx,
        );
        Root::new(desktop, w, cx)
    });
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("typography").visible());
        assert!(w.try_find("selection-tools").is_none());
        assert!(w.find("binder").visible());
        w.input("Vera", cx);
        w.press("ctrl-2", cx);
        assert!(w.try_find("typography").is_none());
        assert!(w.find("edit").visible());
        w.press("ctrl-shift-down", cx);
        w.press("ctrl-3", cx);
        w.press("ctrl-z", cx);
        w.press("ctrl-1", cx);
        assert!(w.find("typography").visible());
        assert!(w.try_find("selection-tools").is_none());
        select_view(w, cx, "Editor dividido");
        assert_eq!(w.find_all("lock").len(), 2);
        assert_eq!(
            w.find("active-pane").label(),
            Some("Panel activo 2 · El faro dormido")
        );
        w.press("ctrl-pagedown", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(
            w.find("active-pane").label(),
            Some("Panel activo 2 · La casa azul")
        );
        w.press("f8", cx);
        assert_eq!(
            w.find("active-pane").label(),
            Some("Panel activo 1 · El faro dormido")
        );
        assert_eq!(w.find_all("pane-title")[0].selected(), Some(true));
        select_view(w, cx, "Concentración");
        assert!(w.find("escape").visible());
        assert!(w.try_find("binder").is_none());
        w.press("escape", cx);
        assert!(w.find("binder").visible());
        assert_eq!(w.find_all("lock").len(), 2);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        select_view(w, cx, "Una escena");
        assert!(w.try_find("lock").is_none());
        assert!(w.try_find("active-pane").is_none());
        w.press("ctrl-k", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("Proyecto").visible());
        w.press("escape", cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn welcome_does_not_create_a_demo_until_requested_and_can_return(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let data = folder.path().join("data");
    let library = Arc::new(LocalLibrary::new(
        folder.path().join("config"),
        data.clone(),
        folder.path().into(),
    ));
    let reader = Arc::clone(&library);
    cx.update(gpui_kit::init);
    let window = cx.open_window(size(px(1360.), px(850.)), |w, cx: &mut Context<Root>| {
        let desktop = Desktop::open(library, lunita_proofreading::Spanish::shared(), None, w, cx);
        Root::new(desktop, w, cx)
    });
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("new-story").visible());
        assert!(w.find("open-story").visible());
        assert!(!data.exists());
        assert!(w.find("frontispiece").visible());
        w.click("example", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("typography").visible());
        assert!(w.try_find("selection-tools").is_none());
        assert!(data.join("La última marea.lun").is_file());
        w.press("ctrl-a", cx);
        w.input("Versión inicial", cx);
        w.press("ctrl-s", cx);
        w.input(" y última línea.", cx);
        w.click("return-home", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find(("recent", 0usize)).visible());
        assert_eq!(
            reader.example().unwrap().body.text(),
            "Versión inicial y última línea."
        );
        w.hover(("recent", 0usize), cx);
        w.click(("forget", 0usize), cx);
        assert!(w.try_find(("recent", 0usize)).is_none());
        assert!(data.join("La última marea.lun").is_file());
        assert!(w.find("new-story").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn create_novel_from_title_and_choose_a_recent_story(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let library = Arc::new(LocalLibrary::new(
        folder.path().join("config"),
        folder.path().join("data"),
        folder.path().into(),
    ));
    cx.update(gpui_kit::init);
    let window = cx.open_window(size(px(1440.), px(900.)), |w, cx: &mut Context<Root>| {
        let desktop = Desktop::open(library, lunita_proofreading::Spanish::shared(), None, w, cx);
        Root::new(desktop, w, cx)
    });
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        w.press("ctrl-n", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        w.input("Bajo el río", cx);
        w.click(("template", 1usize), cx);
        w.click("create-story", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("return-home").visible());
        assert!(folder.path().join("Bajo el río.lun").is_file());
        w.press("ctrl-shift-w", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click(("recent", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("return-home").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn keyboard_shortcut_remap_preserves_the_other_actions(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().unwrap();
    let library = Arc::new(LocalLibrary::new(
        temp.path().join("config"),
        temp.path().join("data"),
        temp.path().into(),
    ));
    let path = library.example().unwrap().path;
    let reader = Arc::clone(&library);
    cx.update(gpui_kit::init);
    let window = cx.open_window(size(px(1440.), px(900.)), |w, cx: &mut Context<Root>| {
        let desktop = Desktop::open(
            library,
            lunita_proofreading::Spanish::shared(),
            Some(path),
            w,
            cx,
        );
        Root::new(desktop, w, cx)
    });
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        w.press("f1", cx);
        assert!(w.find("apply-keys").visible());
        w.click(("shortcut", 1usize), cx);
        w.press("ctrl-1", cx);
        w.press("f10", cx);
        w.click("apply-keys", cx);
    })
    .unwrap();
    cx.run_until_parked();
    // The dialog restores keyboard focus when its exit animation finishes.
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(300));
    cx.run_until_parked();
    assert_eq!(
        reader
            .preferences()
            .unwrap()
            .shortcuts
            .get("Cards")
            .map(String::as_str),
        Some("f10")
    );
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        w.press("ctrl-2", cx);
        assert!(w.find("typography").visible());
        assert!(w.try_find("selection-tools").is_none());
        assert!(w.focused(cx).is_some());

        w.press("f10", cx);
        assert!(w.find("edit").visible());
        w.press("ctrl-1", cx);
        assert!(w.find("typography").visible());
        assert!(w.try_find("selection-tools").is_none());
        w.press("f9", cx);
        assert!(w.find("history").visible());
        w.press("f1", cx);
        w.click("defaults", cx);
        w.click("apply-keys", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(reader.preferences().unwrap().shortcuts.is_empty());
}

#[gpui_kit::test]
fn continuous_prose_keeps_edits_cursors_and_undo_inside_each_scene(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let library = Arc::new(LocalLibrary::new(
        folder.path().join("config"),
        folder.path().join("data"),
        folder.path().into(),
    ));
    let reader = Arc::clone(&library);
    let opened = library.example().unwrap();
    let first = opened.active;
    let second = opened.project.text_neighbors(first, true).next().unwrap();
    let before = opened.body.text();
    let after = opened.repository.load(second).unwrap().text();
    let path = opened.path.clone();
    drop(opened);
    cx.update(gpui_kit::init);
    let window = cx.open_window(size(px(1440.), px(900.)), |w, cx: &mut Context<Root>| {
        let desktop = Desktop::open(
            library,
            lunita_proofreading::Spanish::shared(),
            Some(path),
            w,
            cx,
        );
        Root::new(desktop, w, cx)
    });
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        select_view(w, cx, "Escritura continua");
        w.press("ctrl-end", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        w.input("X", cx);
        w.press("right", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        w.input("Brisa ", cx);
        w.press("ctrl-home", cx);
        w.press("left", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        w.press("ctrl-z", cx);
        w.press("right", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        w.press("ctrl-2", cx);
        w.press("ctrl-1", cx);
        w.input("¡", cx);
        w.press("f5", cx);
        select_view(w, cx, "Editor dividido");
        assert_eq!(w.find_all("lock").len(), 2);
        w.press("f5", cx);
        assert!(w.try_find("lock").is_none());
        w.press("ctrl-shift-w", cx);
    })
    .unwrap();
    cx.run_until_parked();
    let saved = reader.example().unwrap();
    assert_eq!(saved.active, second);
    assert_eq!(saved.repository.load(first).unwrap().text(), before);
    assert_eq!(saved.body.text(), format!("¡Brisa {after}"));
}

#[gpui_kit::test]
fn smallest_window_at_double_scale_keeps_primary_actions_and_selected_card_visible(
    cx: &mut TestAppContext,
) {
    use lunita_application::Preferences;

    let folder = tempfile::tempdir().unwrap();
    let library = Arc::new(LocalLibrary::new(
        folder.path().join("config"),
        folder.path().join("data"),
        folder.path().into(),
    ));
    let mut prefs = Preferences::default();
    prefs.scale = 2.;
    prefs.reduced_motion = true;
    prefs.remember(folder.path().join("Otra historia.lun"));
    library.save_preferences(&prefs).unwrap();
    cx.update(gpui_kit::init);
    let window = cx.open_window(size(px(700.), px(460.)), |w, cx: &mut Context<Root>| {
        let desktop = Desktop::open(library, lunita_proofreading::Spanish::shared(), None, w, cx);
        Root::new(desktop, w, cx)
    });
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.rem_size(), px(32.));
        for name in ["new-story", "open-story"] {
            let button = w.find(name);
            assert!(button.visible());
            assert!(button.bounds().bottom() <= w.viewport_size().height);
        }
        w.press("ctrl-shift-o", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        let submit = w.find("submit").bounds();
        for label in ["Original", "Guardar en"] {
            let field = w.find_by_label(label);
            assert!(field.visible());
            assert!(field.bounds().bottom() <= submit.top());
        }
        w.press("escape", cx);
        w.press("ctrl-e", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        w.press("ctrl-2", cx);
        w.render_frame(cx);
        let card = w.find_by_label("El faro dormido");
        let list = w.find("planning-list");
        assert!(card.visible());
        assert_eq!(card.selected(), Some(true));
        assert!(card.bounds().top() >= list.bounds().top());
        assert!(card.bounds().bottom() <= list.bounds().bottom());
    })
    .unwrap();
    for (button, last) in [("project-menu", "Salir de Lunita"), ("settings", "200 %")] {
        cx.run_until_parked();
        cx.update_window(window.into(), |_, w, cx| {
            w.click(button, cx);
            w.render_frame(cx);
            if button == "project-menu" {
                assert!(w.find_by_label("Inicio y recientes").visible());
            }
            let menu = w.find("popup-menu").bounds();
            assert!(menu.top() >= px(0.) && menu.bottom() <= w.viewport_size().height);
            w.scroll(
                "popup-menu",
                gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(-1200.))),
                cx,
            );
            w.render_frame(cx);
            let item = w.find_by_label(last);
            assert!(item.visible());
            assert!(item.bounds().bottom() <= menu.bottom());
            w.press("escape", cx);
            w.render_frame(cx);
        })
        .unwrap();
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(300));
    }
    cx.update_window(window.into(), |_, w, cx| {
        w.press("ctrl-1", cx);
        w.press("ctrl-shift-d", cx);
        w.render_frame(cx);
        let headers = w.find_all("pane-title");
        assert_eq!(headers.len(), 2);
        // Even at 200% each pane has space for two complete default lines.
        let text_height = headers[1].bounds().top() - headers[0].bounds().bottom();
        assert!(text_height >= w.rem_size() * 3.92);
        assert!(w.try_find("bold").is_none());
        assert_eq!(w.find_all("pane-format").len(), 1);
        w.click("pane-format", cx);
        w.render_frame(cx);
        assert!(w.find_by_label("Negrita").visible());
        assert!(w.find_by_label("Resaltar").visible());
        w.press("escape", cx);
        w.press("f11", cx);
        assert!(w.find("escape").visible());
        w.input("Vera", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        // With reduced motion no animation clock needs to advance.
        assert!(w.try_find("escape").is_none());
        w.press("escape", cx);
        assert!(w.find("pane-format").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn plan_selection_can_replace_unloaded_text_split_and_capture_versions(cx: &mut TestAppContext) {
    use std::time::Duration;

    let folder = tempfile::tempdir().unwrap();
    let library = Arc::new(LocalLibrary::new(
        folder.path().join("config"),
        folder.path().join("data"),
        folder.path().into(),
    ));
    let reader = Arc::clone(&library);
    let opened = library.example().unwrap();
    let first = opened.active;
    let second = opened.project.text_neighbors(first, true).next().unwrap();
    let before = opened.body.text();
    let after = opened.repository.load(second).unwrap().text();
    let path = opened.path.clone();
    drop(opened);

    cx.update(gpui_kit::init);
    let window = cx.open_window(size(px(1440.), px(900.)), |w, cx: &mut Context<Root>| {
        let desktop = Desktop::open(
            library,
            lunita_proofreading::Spanish::shared(),
            Some(path),
            w,
            cx,
        );
        Root::new(desktop, w, cx)
    });
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        w.press("ctrl-2", cx);
        w.press("right", cx);
        assert_eq!(w.find_by_label("La casa azul").selected(), Some(true));
        w.press("ctrl-h", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(300));
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.simulate_next_frame(cx);
        w.render_frame(cx);
        w.input("llavero", cx);
        assert_eq!(w.find_by_label("Buscar").value(), Some("llavero"));
    })
    .unwrap();
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(180));
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_ne!(w.find("replace").disabled(), Some(true));
        w.press("tab", cx);
        w.input("bolsillo", cx);
        w.click("replace", cx);
        w.simulate_next_frame(cx);
        w.render_frame(cx);
        assert_eq!(w.find_by_label("Buscar").value(), Some("llavero"));
        assert_eq!(w.find_by_label("Sustituir por").value(), Some("bolsillo"));
        assert!(w.find("replace-undo").visible());
        w.press("escape", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(300));
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("typography").visible());
        assert!(w.try_find("selection-tools").is_none());
        w.press("ctrl-3", cx);
        w.press("down", cx);
        assert_eq!(
            w.find_by_label("Las voces del puerto").selected(),
            Some(true)
        );
        w.press("ctrl-shift-d", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find_all("lock").len(), 2);
        w.press("ctrl-shift-d", cx);
        w.press("ctrl-2", cx);
        w.press("right", cx);
        w.press("f9", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        let snapshot = w.find("snapshot");
        assert!(snapshot.visible());
        assert_ne!(snapshot.disabled(), Some(true));
        assert!(w.try_find("snapshot-count").is_none());
        w.click("snapshot", cx);
        w.render_frame(cx);
        w.click("accept", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(300));
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("snapshot-count").label(), Some("1 instantánea"));
        w.click("history", cx);
        assert_eq!(w.find("snapshot-count").label(), Some("1 instantánea"));
        w.press("left", cx);
        assert!(w.try_find("snapshot-count").is_none());
        w.press("right", cx);
        assert_eq!(w.find("snapshot-count").label(), Some("1 instantánea"));
        w.press("ctrl-shift-w", cx);
    })
    .unwrap();
    cx.run_until_parked();
    let saved = reader.example().unwrap();
    assert_eq!(saved.repository.load(first).unwrap().text(), before);
    assert_eq!(
        saved.repository.load(second).unwrap().text(),
        after.replacen("llavero", "bolsillo", 1)
    );
}

#[gpui_kit::test]
fn typing_without_pauses_saves_before_the_writer_stops(cx: &mut TestAppContext) {
    use std::time::Duration;
    let folder = tempfile::tempdir().unwrap();
    let library = Arc::new(LocalLibrary::new(
        folder.path().join("config"),
        folder.path().join("data"),
        folder.path().into(),
    ));
    let path = folder.path().join("La costa.lun");
    let copy = folder.path().join("Leído del disco.lun");
    let created = library.create(&path, "La costa").unwrap();
    assert!(created.body.is_empty());
    drop(created);
    let reader = Arc::clone(&library);
    let disk_text = || {
        // Snapshot after the worker has parked, without closing the editor,
        // issuing a manual save or opening the live project a second time.
        std::fs::copy(&path, &copy).unwrap();
        reader.open(&copy).unwrap().body.text()
    };
    cx.update(gpui_kit::init);
    let window = cx.open_window(size(px(1360.), px(850.)), |w, cx: &mut Context<Root>| {
        let desktop = Desktop::open(
            library,
            lunita_proofreading::Spanish::shared(),
            Some(path.clone()),
            w,
            cx,
        );
        Root::new(desktop, w, cx)
    });
    cx.run_until_parked();
    let write = |cx: &mut TestAppContext, text: &str| {
        cx.update_window(window.into(), |_, w, cx| {
            w.render_frame(cx);
            w.input(text, cx);
        })
        .unwrap();
        cx.run_until_parked();
    };
    let advance = |cx: &mut TestAppContext, ms| {
        cx.executor().advance_clock(Duration::from_millis(ms));
        cx.run_until_parked();
    };
    for _ in 0..24 {
        write(cx, "a");
        advance(cx, 400);
    }
    write(cx, "á");
    advance(cx, 399);
    assert!(disk_text().is_empty());
    advance(cx, 1);
    let first = format!("{}á", "a".repeat(24));
    assert_eq!(disk_text(), first);
    write(cx, "b");
    advance(cx, 300);
    write(cx, "ñ");
    advance(cx, 499);
    assert_eq!(disk_text(), first);
    advance(cx, 1);
    assert_eq!(disk_text(), format!("{first}bñ"));
}

#[gpui_kit::test]
fn selection_counts_follow_the_active_pane_and_ignore_stale_results(cx: &mut TestAppContext) {
    use gpui_kit::ClipboardItem;
    use std::time::Duration;
    let folder = tempfile::tempdir().unwrap();
    let library = Arc::new(LocalLibrary::new(
        folder.path().join("config"),
        folder.path().join("data"),
        folder.path().into(),
    ));
    let path = folder.path().join("Marea.lun");
    drop(library.create(&path, "Marea").unwrap());
    cx.update(gpui_kit::init);
    let window = cx.open_window(size(px(1440.), px(900.)), |w, cx: &mut Context<Root>| {
        let desktop = Desktop::open(
            library,
            lunita_proofreading::Spanish::shared(),
            Some(path),
            w,
            cx,
        );
        Root::new(desktop, w, cx)
    });
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("scene-stats").visible());
        let paragraph = "Mar de luz ".repeat(1000);
        cx.write_to_clipboard(ClipboardItem::new_string(format!(
            "{paragraph}\n{paragraph}"
        )));
        w.press("ctrl-v", cx);
        w.press("ctrl-home", cx);
        w.press("ctrl-shift-down", cx);
        assert_eq!(
            w.find("selection-stats").label(),
            Some("Selección, 11\u{a0}001 caracteres")
        );
    })
    .unwrap();
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(90));
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(
            w.find("selection-stats").label(),
            Some("Selección, 3\u{a0}000 de 6\u{a0}000 palabras · 11\u{a0}001 caracteres")
        );
        w.press("ctrl-home", cx);
        w.press("ctrl-shift-down", cx);
        w.press("ctrl-a", cx);
        assert_eq!(
            w.find("selection-stats").label(),
            Some("Selección, 6\u{a0}000 de 6\u{a0}000 palabras · 22\u{a0}001 caracteres")
        );
        select_view(w, cx, "Editor dividido");
        w.press("ctrl-home", cx);
        w.press("shift-right", cx);
        assert_eq!(
            w.find("selection-stats").label(),
            Some("Selección, 1 de 6\u{a0}000 palabras · 1 carácter")
        );
        w.press("f8", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(90));
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(
            w.find("selection-stats").label(),
            Some("Selección, 6\u{a0}000 de 6\u{a0}000 palabras · 22\u{a0}001 caracteres")
        );
        w.press("right", cx);
        assert!(w.find("scene-stats").visible());
        assert!(w.try_find("selection-stats").is_none());
    })
    .unwrap();
}

#[cfg(target_os = "linux")]
#[gpui_kit::test]
fn client_controls_close_after_the_last_pending_edit(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let library = Arc::new(LocalLibrary::new(
        dir.path().join("config"),
        dir.path().join("data"),
        dir.path().into(),
    ));
    let reader = Arc::clone(&library);
    cx.update(gpui_kit::init);
    let window = cx.open_window(size(px(1280.), px(850.)), |w, cx: &mut Context<Root>| {
        let desktop = Desktop::open(library, lunita_proofreading::Spanish::shared(), None, w, cx);
        Root::new(desktop, w, cx)
    });
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(
            w.try_find("close").is_none(),
            "server draws its own controls"
        );
    })
    .unwrap();
    cx.simulate_window_decorations_change(
        window.into(),
        gpui_kit::Decorations::Client {
            tiling: gpui_kit::Tiling::default(),
        },
    );
    cx.update_window(window.into(), |_, w, cx| {
        w.refresh();
        w.render_frame(cx);
        for name in ["close", "minimize", "maximize"] {
            assert!(w.find(name).visible());
        }
        w.click("new-story", cx);
        assert!(w.find("close").visible());
        w.press("escape", cx);
        w.click("example", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("close").visible());
        w.press("f11", cx);
        w.click("escape", cx);
        assert!(w.find("view").visible());
        w.press("ctrl-a", cx);
        w.input("La luz sigue encendida.", cx);
        w.press("ctrl-s", cx);
        w.input(" Incluso al cerrar.", cx);
        w.press("f11", cx);
        w.click("close", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(cx.windows().is_empty());
    // Drop window-owned entities and let the repository worker release its file.
    cx.update(|_| {});
    cx.run_until_parked();
    assert_eq!(
        reader.example().unwrap().body.text(),
        "La luz sigue encendida. Incluso al cerrar."
    );
}

#[gpui_kit::test]
fn folding_an_outline_keeps_totals_and_does_not_collapse_the_binder(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let library = Arc::new(LocalLibrary::new(
        dir.path().join("config"),
        dir.path().join("data"),
        dir.path().into(),
    ));
    let opened = library.example().unwrap();
    let path = opened.path.clone();
    let scene = opened.active;
    let part = opened.project.node(scene).unwrap().parent.unwrap();
    let first = opened.project.node(part).unwrap().children[0];
    drop(opened);
    cx.update(gpui_kit::init);
    let window = cx.open_window(size(px(1440.), px(928.)), |w, cx: &mut Context<Root>| {
        let desktop = Desktop::open(
            library,
            lunita_proofreading::Spanish::shared(),
            Some(path),
            w,
            cx,
        );
        Root::new(desktop, w, cx)
    });
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("inspector", cx);
        w.press("ctrl-3", cx);
        assert_eq!(w.find(("words", part.get())).label(), Some("583 palabras"));
        assert_eq!(
            w.find(("goal", part.get())).label(),
            Some("Meta parcial de 450 palabras · 1 de 5 escenas con meta")
        );
        assert_eq!(w.find(("goal", first.get())).label(), Some("Sin meta"));
        assert_eq!(
            w.find(("goal", scene.get())).label(),
            Some("Meta de 450 palabras")
        );
        assert!(w.find(("plan-item", scene.get())).visible());
        w.click(("fold", part.get()), cx);
        assert_eq!(w.find(("fold", part.get())).expanded(), Some(false));
        assert_eq!(w.find(("plan-item", part.get())).selected(), Some(true));
        assert_eq!(w.find("goal-progress").label(), Some("246 de 450 palabras"));
        assert_eq!(
            w.find("goal-coverage").label(),
            Some("1 de 5 escenas con meta")
        );
        assert!(w.try_find(("plan-item", scene.get())).is_none());
        assert_eq!(w.find(("words", part.get())).label(), Some("583 palabras"));
        w.press("right", cx);
        assert_eq!(w.find(("fold", part.get())).expanded(), Some(true));
        w.press("right", cx);
        assert_eq!(w.find(("plan-item", first.get())).selected(), Some(true));
        w.press("left", cx);
        w.press("left", cx);
        assert_eq!(w.find(("fold", part.get())).expanded(), Some(false));
        w.click(("tree-item", scene.get()), cx);
        assert_eq!(w.find(("fold", part.get())).expanded(), Some(true));
        assert_eq!(w.find(("plan-item", scene.get())).selected(), Some(true));
        w.click("fold-all", cx);
        assert_eq!(w.find_all("fold-all").len(), 1);
        assert_eq!(w.find(("fold", part.get())).expanded(), Some(false));
        assert_eq!(w.find(("words", part.get())).label(), Some("583 palabras"));
        w.click("fold-all", cx);
        assert_eq!(w.find(("fold", part.get())).expanded(), Some(true));
        assert!(w.find(("plan-item", scene.get())).visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn cards_preserve_section_breaks_and_reveal_the_active_scene_after_resize(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let library = Arc::new(LocalLibrary::new(
        dir.path().join("config"),
        dir.path().join("data"),
        dir.path().into(),
    ));
    let path = library.example().unwrap().path;
    cx.update(gpui_kit::init);
    let window = cx.open_window(size(px(1440.), px(928.)), |w, cx: &mut Context<Root>| {
        let desktop = Desktop::open(
            library,
            lunita_proofreading::Spanish::shared(),
            Some(path),
            w,
            cx,
        );
        Root::new(desktop, w, cx)
    });
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        // Use the three-column board with both panels open, then resize.
        w.click("inspector", cx);
        w.press("ctrl-2", cx);
        for (first, title) in [
            (0usize, "Parte I · La isla · 5 escenas  ·  583 palabras"),
            (5, "Parte II · La deriva · 2 escenas  ·  100 palabras"),
            (7, "Parte III · El regreso · 1 escena  ·  34 palabras"),
        ] {
            assert_eq!(w.find(("section", first)).label(), Some(title));
        }
        assert!(
            w.find_by_label("Bajamar").bounds().bottom()
                <= w.find(("section", 5usize)).bounds().top()
        );
        assert!(w.try_find("sidebar-art").is_none());
        assert!(w.find("settings").visible());
        w.press("down", cx);
        assert_eq!(w.find_by_label("Bajamar").selected(), Some(true));
        w.press("down", cx);
        assert_eq!(w.find_by_label("Tres destellos").selected(), Some(true));
        w.press("down", cx);
        assert_eq!(w.find_by_label("La otra orilla").selected(), Some(true));
    })
    .unwrap();
    for (width, height) in [(1130., 650.), (700., 460.), (1440., 928.)] {
        cx.simulate_window_resize(window.into(), size(px(width), px(height)));
        cx.run_until_parked();
        cx.update_window(window.into(), |_, w, cx| {
            w.render_frame(cx);
            let card = w.find_by_label("La otra orilla");
            let list = w.find("planning-list");
            assert!(card.visible() && card.selected() == Some(true));
            assert!(card.bounds().top() >= list.bounds().top());
            assert!(card.bounds().bottom() <= list.bounds().bottom());
            if width == 1130. {
                assert!(w.find("binder").visible());
                assert!(w.try_find("sidebar-art").is_none());
            }
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn a_full_recent_list_fits_the_start_page_without_opening_any_story(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let library = Arc::new(LocalLibrary::new(
        dir.path().join("config"),
        dir.path().join("data"),
        dir.path().into(),
    ));
    let mut prefs = library.preferences().unwrap();
    prefs.reduced_motion = true;
    for index in 1..=8 {
        prefs.remember(dir.path().join(format!("Historia {index}.lun")));
    }
    // Deliberately invalid contents. Listing the date only needs metadata.
    std::fs::write(dir.path().join("Historia 8.lun"), b"unopened").unwrap();
    library.save_preferences(&prefs).unwrap();
    cx.update(gpui_kit::init);
    let window = cx.open_window(size(px(1440.), px(928.)), |w, cx: &mut Context<Root>| {
        let desktop = Desktop::open(library, lunita_proofreading::Spanish::shared(), None, w, cx);
        Root::new(desktop, w, cx)
    });
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("frontispiece").is_none());
        let first = w.find(("recent", 0usize));
        let last = w.find(("recent", 7usize));
        assert_eq!(first.label(), Some("Continuar Historia 8"));
        assert_eq!(last.label(), Some("Continuar Historia 1"));
        assert!(first.visible() && last.visible());
        assert!(first.bounds().top() >= w.find("example").bounds().bottom());
        assert!(last.bounds().bottom() <= w.find("import-story").bounds().top());
        assert!(w.find("import-story").bounds().bottom() <= w.viewport_size().height);
        assert_eq!(w.find("example").label(), Some("Abrir ejemplo"));
        assert_eq!(w.find(("modified", 0usize)).label(), Some("Ahora"));
        assert!(w.try_find(("modified", 7usize)).is_none());
        w.hover(("recent", 7usize), cx);
        w.click(("forget", 7usize), cx);
        w.render_frame(cx);
        assert!(w.try_find(("recent", 7usize)).is_none());
        assert!(w.find(("recent", 6usize)).visible());
    })
    .unwrap();
    assert!(!dir.path().join("data").exists());
}

#[gpui_kit::test]
fn the_index_keeps_navigation_in_view_when_opening_the_research_tree(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let library = Arc::new(LocalLibrary::new(
        dir.path().join("config"),
        dir.path().join("data"),
        dir.path().into(),
    ));
    let opened = library.example().unwrap();
    let item = |name: &str| {
        opened
            .project
            .nodes()
            .find(|n| n.title == name)
            .unwrap()
            .id
            .get()
    };
    let folders = [
        item("Parte II · La deriva"),
        item("Parte III · El regreso"),
        item("Investigación"),
        item("Personajes"),
    ];
    let last = item("Papelera");
    let path = opened.path.clone();
    drop(opened);
    cx.update(gpui_kit::init);
    let window = cx.open_window(size(px(1440.), px(928.)), |w, cx: &mut Context<Root>| {
        let desktop = Desktop::open(
            library,
            lunita_proofreading::Spanish::shared(),
            Some(path),
            w,
            cx,
        );
        Root::new(desktop, w, cx)
    });
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("sidebar-art").is_none());
        assert!(w.find("settings").visible());
        for id in folders {
            w.click(("expand", id), cx);
            w.render_frame(cx);
            assert_eq!(w.find(("tree-item", id)).expanded(), Some(true));
        }
        assert!(w.try_find("sidebar-art").is_none());
        let trash = w.find(("tree-item", last));
        assert!(trash.visible());
        assert!(trash.bounds().bottom() <= w.find("book-goal").bounds().top());
        w.click(("expand", folders[2]), cx);
        w.render_frame(cx);
        assert!(w.try_find("sidebar-art").is_none());
        assert!(w.find("settings").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn focus_mode_fades_after_an_edit_without_moving_the_page(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let library = Arc::new(LocalLibrary::new(
        dir.path().join("config"),
        dir.path().join("data"),
        dir.path().into(),
    ));
    let path = library.example().unwrap().path;
    cx.update(gpui_kit::init);
    let window = cx.open_window(size(px(1280.), px(850.)), |w, cx: &mut Context<Root>| {
        let desktop = Desktop::open(
            library,
            lunita_proofreading::Spanish::shared(),
            Some(path),
            w,
            cx,
        );
        Root::new(desktop, w, cx)
    });
    cx.run_until_parked();
    cx.simulate_window_decorations_change(
        window.into(),
        gpui_kit::Decorations::Client {
            tiling: gpui_kit::Tiling::default(),
        },
    );
    let strip = cx
        .update_window(window.into(), |_, w, cx| {
            w.render_frame(cx);
            w.press("f11", cx);
            assert!(w.find("escape").visible());
            assert!(w.find("close").visible());
            let strip = w.find("focus-strip").bounds();
            w.press("right", cx);
            assert!(w.find("escape").visible());
            w.input("Vera", cx);
            w.render_frame(cx);
            strip
        })
        .unwrap();
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(275));
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("focus-strip").bounds(), strip);
        assert!(w.try_find("escape").is_none());
        assert!(w.try_find("close").is_none());
        w.hover("focus-strip", cx);
        w.render_frame(cx);
        assert!(w.find("escape").visible());
        assert!(w.find("close").visible());
        assert_eq!(w.find("focus-strip").bounds(), strip);
        w.press("escape", cx);
        assert!(w.find("view").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn snapshot_labels_and_restore_survive_a_resize(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let library = Arc::new(LocalLibrary::new(
        dir.path().join("config"),
        dir.path().join("data"),
        dir.path().into(),
    ));
    let mut prefs = library.preferences().unwrap();
    prefs.reduced_motion = true;
    library.save_preferences(&prefs).unwrap();
    let path = dir.path().join("El faro.lun");
    let mut opened = library.create(&path, "El faro").unwrap();
    let id = opened.active;
    let mut ws = lunita_application::Workspace::new(opened.project, id, opened.body);
    ws.edit(id, |draft| draft.insert("Marea alta.", false));
    ws.snapshot(id, "Antes del cambio").unwrap();
    ws.edit(id, |draft| draft.insert(" Sopla el viento.", false));
    opened.repository.save(&ws.pending()).unwrap();
    let version = opened.repository.versions(id).unwrap()[0].id;
    drop(opened.repository);
    let reader = Arc::clone(&library);
    cx.update(gpui_kit::init);
    let window = cx.open_window(size(px(1440.), px(928.)), |w, cx: &mut Context<Root>| {
        let desktop = Desktop::open(
            library,
            lunita_proofreading::Spanish::shared(),
            Some(path.clone()),
            w,
            cx,
        );
        Root::new(desktop, w, cx)
    });
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        w.press("f9", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        let item = w.find(("version", version));
        let label = item.label().unwrap();
        assert!(label.starts_with("Comparar Antes del cambio · "));
        assert!(label.ends_with(" · 2 palabras"));
        assert!(!label.contains("UTC"));
        w.click(("version", version), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(
            w.find(("compare-label", 0usize)).label(),
            Some("Actual · 5 palabras")
        );
        assert_eq!(
            w.find(("compare-label", 1usize)).label(),
            Some("Instantánea · 2 palabras")
        );
        assert_eq!(w.find("word-delta").label(), Some("Actual · +3 palabras"));
        assert_eq!(
            w.find("change-position").label(),
            Some("Ir al cambio 1 de 1")
        );
        assert_eq!(w.find(("change-key", 0usize)).label(), Some("+ Añadido"));
        assert!(w.try_find(("change-key", 1usize)).is_none());
        assert!(w.try_find("change-next").is_none());
        let action = w.find("restore").bounds();
        assert!(action.left() > w.viewport_size().width * 0.70);
        assert!(action.size.width < px(240.));
        w.click("change-position", cx);
    })
    .unwrap();
    cx.simulate_window_resize(window.into(), size(px(700.), px(460.)));
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        for index in [0usize, 1] {
            w.click(("compare-tab", index), cx);
            w.render_frame(cx);
            assert_eq!(w.find(("compare-tab", index)).selected(), Some(true));
            assert!(w.find("restore").visible());
        }
        w.click("restore", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(300));
    // The Inspector is a drawer at 700 px. Restore desktop width before
    // checking the saved count in its pinned header.
    cx.simulate_window_resize(window.into(), size(px(1440.), px(928.)));
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("snapshot-count").label(), Some("2 instantáneas"));
        w.press("ctrl-shift-w", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("new-story").visible());
    })
    .unwrap();
    cx.run_until_parked();
    let reopened = reader.open(&path).unwrap();
    assert_eq!(reopened.body.text(), "Marea alta.");
    let versions = reopened.repository.versions(id).unwrap();
    assert_eq!(versions.len(), 2);
    assert_eq!(versions[0].name, "Antes de restaurar");
    assert_eq!(
        reopened
            .repository
            .version(id, versions[0].id)
            .unwrap()
            .text(),
        "Marea alta. Sopla el viento."
    );
}

#[gpui_kit::test]
fn a_failed_copy_does_not_mask_or_dismiss_the_save_error(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let library = Arc::new(LocalLibrary::new(
        dir.path().join("config"),
        dir.path().join("data"),
        dir.path().into(),
    ));
    let mut prefs = library.preferences().unwrap();
    prefs.reduced_motion = true;
    library.save_preferences(&prefs).unwrap();
    let reader = Arc::clone(&library);
    let path = dir.path().join("Marea.lun");
    let taken = dir.path().join("Marea - copia.lun");
    std::fs::write(&taken, b"otra historia").unwrap();
    drop(library.create(&path, "Marea").unwrap());
    cx.update(gpui_kit::init);
    let window = cx.open_window(size(px(1440.), px(928.)), |w, cx: &mut Context<Root>| {
        let desktop = Desktop::open(
            library,
            lunita_proofreading::Spanish::shared(),
            Some(path.clone()),
            w,
            cx,
        );
        Root::new(desktop, w, cx)
    });
    cx.run_until_parked();
    let blocker = rusqlite::Connection::open(&path).unwrap();
    blocker.execute_batch("BEGIN IMMEDIATE").unwrap();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        w.input("La última línea.", cx);
        w.press("ctrl-q", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), 1);
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find_all("save").len(), 1);
        assert_eq!(w.find("save").label(), Some("Reintentar"));
        assert!(w.find("save-error").label().unwrap().contains("en uso"));
        w.click("rescue", cx);
        w.render_frame(cx);
        // The default destination already contains another project.
        w.click("submit", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(300));
    cx.run_until_parked();
    assert_eq!(std::fs::read(&taken).unwrap(), b"otra historia");
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("save-error").visible());
        assert!(
            w.find("file-notice")
                .label()
                .unwrap()
                .starts_with("No se guardó la copia.")
        );
        w.click("dismiss", cx);
        assert!(w.try_find("file-notice").is_none());
        assert!(w.find("save-error").visible());
        w.click("rescue", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        w.press("ctrl-a", cx);
        w.input("A salvo.lun", cx);
        w.click("submit", cx);
    })
    .unwrap();
    cx.run_until_parked();
    let rescue = reader.open(&dir.path().join("A salvo.lun")).unwrap();
    assert_eq!(rescue.body.text(), "La última línea.");
    blocker.execute_batch("ROLLBACK").unwrap();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("save-error").visible());
        w.click("save", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("save-error").is_none());
        assert_eq!(w.find("save").label(), Some("Guardado"));
        w.click("return-home", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update(|_| {});
    cx.run_until_parked();
    assert_eq!(reader.open(&path).unwrap().body.text(), rescue.body.text());
}

#[gpui_kit::test]
fn snapshot_changes_wrap_and_cancel_without_editing_the_scene(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let library = Arc::new(LocalLibrary::new(
        dir.path().join("config"),
        dir.path().join("data"),
        dir.path().into(),
    ));
    let path = dir.path().join("La isla.lun");
    let mut opened = library.create(&path, "La isla").unwrap();
    let id = opened.active;
    let mut ws = lunita_application::Workspace::new(opened.project, id, opened.body);
    let text = "Cada día, el viento soplaba desde el mar hacia la isla.\n".repeat(150);
    let before = format!("Mañana con sol.\n{text}Un final muy feliz.");
    let current = format!("Tarde con lluvia.\n{text}Un final triste.");
    ws.edit(id, |draft| draft.insert(&before, false));
    ws.snapshot(id, "Primer final").unwrap();
    ws.edit(id, |draft| draft.restore(current.as_str().into()));
    opened.repository.save(&ws.pending()).unwrap();
    let version = opened.repository.versions(id).unwrap()[0].id;
    drop(opened.repository);
    let reader = Arc::clone(&library);
    cx.update(gpui_kit::init);
    let window = cx.open_window(size(px(1440.), px(928.)), |w, cx: &mut Context<Root>| {
        let desktop = Desktop::open(
            library,
            lunita_proofreading::Spanish::shared(),
            Some(path.clone()),
            w,
            cx,
        );
        Root::new(desktop, w, cx)
    });
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        w.press("f9", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click(("version", version), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(300));
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("word-delta").label(), Some("Actual · −1 palabra"));
        assert_eq!(w.find(("change-key", 0usize)).label(), Some("+ Añadido"));
        assert_eq!(w.find(("change-key", 1usize)).label(), Some("− Retirado"));
        // Two changes on the same line share their margin indicator. Assert
        // on the actual marks below the words, not just the counter.
        let inks = [true, false].map(|added| lunita_ui::theme::revision(added, cx).1);
        let underlines = |w: &gpui_kit::Window| {
            inks.map(|ink| {
                w.painted_quads()
                    .into_iter()
                    .find(|q| {
                        q.background.as_solid() == Some(ink)
                            && q.bounds.size.width > q.bounds.size.height
                    })
                    .expect("the active words in both versions should be underlined")
                    .bounds
                    .origin
            })
        };
        let first = underlines(w);
        for (button, position) in [
            ("change-next", 2),
            ("change-next", 3),
            ("change-next", 1),
            ("change-previous", 3),
        ] {
            w.click(button, cx);
            w.render_frame(cx);
            assert_eq!(
                w.find("change-position").label(),
                Some(format!("Ir al cambio {position} de 3").as_str())
            );
            for (initial, active) in first.into_iter().zip(underlines(w)) {
                match position {
                    1 => assert_eq!(active, initial),
                    2 => {
                        assert_eq!(active.y, initial.y);
                        assert!(active.x > initial.x);
                    }
                    _ => assert!(active.y > initial.y),
                }
            }
        }
        w.press("escape", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(300));
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("restore").is_none());
        w.press("ctrl-shift-w", cx);
    })
    .unwrap();
    cx.run_until_parked();
    let reopened = reader.open(&path).unwrap();
    assert_eq!(reopened.body.text(), current);
    assert_eq!(reopened.repository.versions(id).unwrap().len(), 1);
    assert_eq!(
        reopened.repository.version(id, version).unwrap().text(),
        before
    );
}
