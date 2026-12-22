//! Exercise the project tree, read-only previews, confirmation and autosave
//! through the same desktop composition and .lun repository used by writers.
use gpui_kit::{
    App, AppContext, Context, TestAppContext, Window, WindowHandle,
    base::Root,
    px, size,
    test::{TestQueryExt, TestWindowExt},
};
use lunita_application::{Library, Preferences, Workspace};
use lunita_storage::LocalLibrary;
use lunita_ui::Desktop;
use std::{sync::Arc, time::Duration};

struct Story {
    window: WindowHandle<Root>,
    library: Arc<LocalLibrary>,
    _dir: tempfile::TempDir,
    scene: u64,
    folder: u64,
    trash: u64,
    initial: String,
}

impl Story {
    fn new(cx: &mut TestAppContext, compact: bool) -> Self {
        Self::open(cx, compact, false)
    }

    fn open(cx: &mut TestAppContext, compact: bool, legacy: bool) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let library = Arc::new(LocalLibrary::new(
            dir.path().join("config"),
            dir.path().join("data"),
            dir.path().into(),
        ));
        let mut prefs = Preferences::default();
        prefs.reduced_motion = true;
        prefs.dark = compact;
        prefs.scale = if compact { 2. } else { 1. };
        library.save_preferences(&prefs).unwrap();
        let mut opened = library.example().unwrap();
        let scene = opened.active;
        let initial = opened.body.text();
        let folder = opened.project.node(scene).unwrap().parent.unwrap().get();
        let trash = opened
            .project
            .nodes()
            .find(|n| n.title == "Papelera")
            .unwrap()
            .id
            .get();
        let mut book = Workspace::new(opened.project, scene, opened.body);
        book.snapshot(scene, "Una noche").unwrap();
        let key = book.comment(scene, 0..2, "Revisar").unwrap();
        book.resolve_comment(scene, key, true).unwrap();
        opened.repository.save(&book.pending()).unwrap();
        drop(opened.repository);
        if legacy {
            let db = rusqlite::Connection::open(&opened.path).unwrap();
            db.execute_batch("UPDATE nodes SET metadata=json_set(metadata,'$.notes','Nota anterior') WHERE id=3;
                 INSERT INTO versions(item, title, words, text, marks) VALUES(3, 'Papelera previa', 1, 'Mar', '[]');").unwrap();
        }
        cx.update(gpui_kit::init);
        let local = Arc::clone(&library);
        let dims = if compact {
            size(px(700.), px(460.))
        } else {
            size(px(1440.), px(928.))
        };
        let window = cx.open_window(dims, |w, cx: &mut Context<Root>| {
            let desktop = Desktop::open(
                local,
                lunita_proofreading::Spanish::shared(),
                Some(opened.path),
                w,
                cx,
            );
            Root::new(desktop, w, cx)
        });
        Self {
            window,
            library,
            _dir: dir,
            scene: scene.get(),
            folder,
            trash,
            initial,
        }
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

    fn close(&self, cx: &mut TestAppContext) {
        self.act(cx, |w, cx| w.press("ctrl-shift-w", cx));
        cx.run_until_parked();
    }
}

#[gpui_kit::test]
fn view_bar_keeps_its_place_and_returns_to_the_previous_scene(cx: &mut TestAppContext) {
    let story = Story::new(cx, false);
    for (index, surface) in [
        (0usize, "typography"),
        (1, "planning-list"),
        (2, "planning-list"),
        (3, "atlas-map"),
    ] {
        story.act(cx, |w, cx| {
            let bar = w.find("view-bar").bounds();
            let tree_left = w.find(("tree-item", story.trash)).bounds().left();
            w.click(("tree-item", story.trash), cx);
            w.render_frame(cx);
            assert!(w.find("trash").visible());
            assert_eq!(w.find("view-bar").bounds(), bar);
            assert_eq!(
                w.find(("tree-item", story.trash)).bounds().left(),
                tree_left
            );
            assert_eq!(w.find_all("settings").len(), 1);
            for i in 0usize..4 {
                assert_eq!(w.find(("mode", i)).selected(), Some(false));
            }
            w.click(("mode", index), cx);
        });
        story.act(cx, |w, _| {
            assert!(w.find(surface).visible());
            assert_eq!(w.find(("mode", index)).selected(), Some(true));
            if index != 3 {
                assert_eq!(w.find(("tree-item", story.scene)).selected(), Some(true));
            }
        });
    }
    story.close(cx);
    let prefs = story.library.preferences().unwrap();
    assert_eq!(prefs.bookmarks[0].active.get(), story.scene);
}

#[gpui_kit::test]
fn view_shortcuts_leave_previews_without_restoring_deleted_scenes(cx: &mut TestAppContext) {
    let story = Story::new(cx, false);
    story.act(cx, |w, cx| {
        w.click(("tree-item", story.scene), cx);
        w.press("delete", cx);
    });
    for (i, key) in ["ctrl-1", "ctrl-2", "ctrl-3", "ctrl-4"]
        .into_iter()
        .enumerate()
    {
        story.act(cx, |w, cx| {
            if i != 0 {
                w.click(("tree-item", story.trash), cx);
            }
            w.click(("trash-item", story.scene), cx);
        });
        story.act(cx, |w, cx| {
            assert!(w.find("purge-item").visible());
            assert!(w.find("view-bar").visible());
            w.press(key, cx);
        });
        story.act(cx, |w, _| {
            assert!(w.try_find("purge-item").is_none());
            assert_eq!(w.find(("mode", i)).selected(), Some(true));
        });
    }
    story.close(cx);
    let file = story.library.example().unwrap();
    let prefs = story.library.preferences().unwrap();
    let active = prefs.bookmark(&file.path).unwrap().active;
    assert_eq!(
        Some(active),
        file.project
            .text_neighbors(lunita_domain::Id::MANUSCRIPT, true)
            .next()
    );
    assert!(
        file.project
            .nodes()
            .any(|n| n.id.get() == story.scene && file.project.in_trash(n.id))
    );
}

#[gpui_kit::test]
fn command_palette_can_leave_trash_when_the_bar_does_not_fit(cx: &mut TestAppContext) {
    let story = Story::new(cx, true);
    story.act(cx, |w, cx| w.press("ctrl-shift-p", cx));
    story.act(cx, |w, cx| w.input("Abrir la papelera", cx));
    story.act(cx, |w, cx| w.press("enter", cx));
    story.act(cx, |_, _| {});
    story.act(cx, |w, cx| {
        assert!(w.find("trash").visible());
        assert!(w.try_find("view-bar").is_none());
        w.press("ctrl-shift-p", cx);
    });
    story.act(cx, |w, cx| w.input("Esquema", cx));
    story.act(cx, |w, cx| w.press("enter", cx));
    story.act(cx, |_, _| {});
    story.act(cx, |w, _| assert!(w.find("planning-list").visible()));
    story.close(cx);
    let prefs = story.library.preferences().unwrap();
    assert_eq!(prefs.bookmarks[0].active.get(), story.scene);
}

#[gpui_kit::test]
fn trash_root_is_a_list_and_preview_is_read_only_until_restore(cx: &mut TestAppContext) {
    let story = Story::new(cx, false);
    story.act(cx, |w, cx| {
        w.press("ctrl-alt-d", cx);
        w.click(("tree-item", story.trash), cx);
        w.render_frame(cx);
        assert_eq!(w.find("trash").label(), Some("Papelera · 0 elementos"));
        for id in [
            "empty-trash",
            "typography",
            "inspector",
            "view",
            "active-pane",
        ] {
            assert!(w.try_find(id).is_none(), "unexpected {id}");
        }
        w.press("escape", cx);
        assert!(w.find("typography").visible());
        w.click(("tree-item", story.scene), cx);
        w.press("delete", cx);
        assert_eq!(w.find("trash").label(), Some("Papelera · 1 elemento"));
        w.click(("trash-item", story.scene), cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.find("purge-item").visible());
        double_click_heading(w, cx);
    });
    story.act(cx, |w, cx| {
        assert!(
            w.try_find("accept").is_none(),
            "discarded titles cannot be changed"
        );
        assert!(w.find(("restore-trash", story.scene)).visible());
        for key in ["f11", "f9", "f5", "ctrl-alt-d", "f7", "ctrl-a", "ctrl-c"] {
            w.press(key, cx);
        }
        assert_eq!(
            cx.read_from_clipboard().unwrap().text().as_deref(),
            Some(story.initial.as_str())
        );
        for key in [
            "ctrl-x",
            "ctrl-v",
            "ctrl-b",
            "ctrl-z",
            "backspace",
            "enter",
            "delete",
            "ctrl-h",
        ] {
            w.press(key, cx);
        }
    });
    story.act(cx, |w, cx| {
        assert!(w.find_by_label("Buscar").visible());
        assert!(w.try_find("replace-all").is_none());
        w.press("escape", cx);
    });
    story.act(cx, |w, cx| {
        w.click(("restore-trash", story.scene), cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.find("typography").visible());
        assert!(w.find("inspector").visible());
        w.press("ctrl-home", cx);
        w.input("Después. ", cx);
        double_click_heading(w, cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.find("accept").visible());
        w.press("escape", cx);
    });
    story.close(cx);
    let file = story.library.example().unwrap();
    assert_eq!(file.active.get(), story.scene);
    assert_eq!(file.body.text(), format!("Después. {}", story.initial));
    assert_eq!(file.repository.versions(file.active).unwrap().len(), 1);
    assert_eq!(
        file.project
            .node(file.active)
            .unwrap()
            .parent
            .unwrap()
            .get(),
        story.folder
    );
}

#[gpui_kit::test]
fn empty_trash_counts_nested_items_and_only_removes_them_after_confirmation(
    cx: &mut TestAppContext,
) {
    let story = Story::new(cx, false);
    story.act(cx, |w, cx| {
        w.press("ctrl-3", cx);
        w.click(("tree-item", story.folder), cx);
        w.press("delete", cx);
        assert_eq!(w.find("trash").label(), Some("Papelera · 6 elementos"));
        w.click("empty-trash", cx);
    });
    story.act(cx, |w, cx| {
        assert_eq!(w.find("purge-warning").label(), Some("Se eliminarán definitivamente 6 elementos, 1 instantánea, 1 comentario y 14 vínculos del Atlas. Esta acción no se puede deshacer."));
        w.press("enter", cx);
        w.press("escape", cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.find(("trash-item", story.scene)).visible());
        w.click("empty-trash", cx);
    });
    story.act(cx, |w, cx| w.click("cancel-purge", cx));
    story.act(cx, |w, cx| {
        assert!(w.find(("trash-item", story.folder)).visible());
        w.click("empty-trash", cx);
    });
    story.act(cx, |w, cx| w.click("confirm-purge", cx));
    story.act(cx, |w, _| {
        assert_eq!(w.find("trash").label(), Some("Papelera · 0 elementos"));
        assert!(w.try_find("empty-trash").is_none());
    });
    story.close(cx);
    let file = story.library.example().unwrap();
    assert_eq!(file.active.get(), story.trash);
    assert!(file.project.node(file.active).unwrap().children.is_empty());
    assert!(
        file.project
            .nodes()
            .all(|n| ![story.scene, story.folder].contains(&n.id.get()))
    );
    assert!(file.project.nodes().any(|n| n.title == "Mapa de la isla"));
    assert!(file.snapshot_counts.is_empty());
}

#[gpui_kit::test]
fn one_item_can_be_purged_by_itself_at_double_scale(cx: &mut TestAppContext) {
    let story = Story::new(cx, true);
    story.act(cx, |w, cx| {
        w.press("f6", cx);
        w.press("delete", cx);
        w.press("escape", cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.find("empty-trash").visible());
        w.press("home", cx);
        w.press("enter", cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.find(("restore-trash", story.scene)).visible());
        w.click("purge-item", cx);
    });
    story.act(cx, |w, cx| {
        assert!(
            w.find("purge-warning")
                .label()
                .unwrap()
                .contains("1 elemento, 1 instantánea, 1 comentario y 5 vínculos del Atlas")
        );
        for control in ["cancel-purge", "confirm-purge"] {
            let node = w.find(control);
            assert!(node.visible());
            assert!(node.bounds().bottom() <= px(460.));
            assert!(node.bounds().right() <= px(700.));
        }
        w.click("confirm-purge", cx);
    });
    story.act(cx, |w, _| assert!(w.try_find("empty-trash").is_none()));
    story.close(cx);
    let file = story.library.example().unwrap();
    assert!(file.project.nodes().all(|n| n.id.get() != story.scene));
    assert!(file.project.nodes().any(|n| n.id.get() == story.folder));
}

#[gpui_kit::test]
fn previewing_a_folder_shows_its_contents_and_restores_the_whole_section(cx: &mut TestAppContext) {
    let story = Story::new(cx, false);
    story.act(cx, |w, cx| {
        w.press("f5", cx);
        w.click(("tree-item", story.folder), cx);
        w.press("delete", cx);
        w.click(("trash-item", story.folder), cx);
    });
    story.act(cx, |w, cx| {
        assert_eq!(
            w.find("trash").label(),
            Some("Parte I · La isla · 5 elementos")
        );
        assert!(w.try_find("empty-trash").is_none());
        assert!(w.try_find("typography").is_none());
        assert!(w.find(("trash-item", story.scene)).visible());
        w.press("home", cx);
        w.press("down", cx);
        w.press("enter", cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.find(("restore-trash", story.scene)).visible());
        w.press("escape", cx);
        w.click(("restore-trash", story.folder), cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.find("typography").visible());
        w.click(("tree-item", story.scene), cx);
    });
    story.close(cx);
    let file = story.library.example().unwrap();
    let folder = file
        .project
        .nodes()
        .find(|n| n.id.get() == story.folder)
        .unwrap();
    assert_eq!(folder.children.len(), 5);
    let scene = folder.children[1];
    assert_eq!(scene.get(), story.scene);
    assert_eq!(file.repository.load(scene).unwrap().text(), story.initial);
    assert_eq!(file.repository.versions(scene).unwrap().len(), 1);
}

fn double_click_heading(w: &mut Window, cx: &mut App) {
    use gpui_kit::{InputEvent, MouseButton, MouseDownEvent, point};
    w.dispatch_event(
        MouseDownEvent {
            button: MouseButton::Left,
            position: point(px(730.), px(193.)),
            click_count: 2,
            modifiers: Default::default(),
            first_mouse: false,
        }
        .to_platform_input(),
        cx,
    );
    w.render_frame(cx);
}

#[gpui_kit::test]
fn recovery_refreshes_an_already_open_history_after_the_save_commits(cx: &mut TestAppContext) {
    let story = Story::open(cx, false, true);
    story.act(cx, |w, cx| {
        w.press("f9", cx);
        w.click(("tree-item", story.trash), cx);
    });
    story.act(cx, |w, cx| {
        assert!(w.try_find("empty-trash").is_none());
        w.click("recover-trash-document", cx);
    });
    story.act(cx, |w, _| {
        assert!(w.find("snapshot-count").visible());
        assert!(w.find(("version", 2u64)).visible());
    });
    story.close(cx);
    let file = story.library.example().unwrap();
    let node = file.project.node(file.active).unwrap();
    assert_eq!(node.details.notes, "Nota anterior");
    assert_eq!(
        file.repository.versions(file.active).unwrap()[0].name,
        "Papelera previa"
    );
}
