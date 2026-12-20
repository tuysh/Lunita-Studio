use lunita_application::{Failure, Library, Output, PurgeCounts, Workspace};
use lunita_domain::{Document, Id, Kind, Location, Mark, Selection};
use lunita_storage::LocalLibrary;
use rusqlite::Connection;
use std::fs;
use tempfile::TempDir;

fn library() -> (TempDir, LocalLibrary) {
    let dir = TempDir::new().unwrap();
    let p = dir.path();
    let lib = LocalLibrary::new(p.join("config"), p.join("data"), p.into());
    (dir, lib)
}

#[test]
fn edit_save_reopen_snapshot_restore_and_purge() {
    let (dir, lib) = library();
    let path = dir.path().join("Mañana.lun");
    let mut opened = lib.create(&path, "Mañana").unwrap();
    assert!(matches!(lib.open(&path), Err(Failure::Locked)));
    let id = opened.active;
    let mut w = Workspace::new(opened.project, id, opened.body);
    w.edit(id, |d| {
        d.insert("El día 🌅", false);
        d.select(Selection { anchor: 3, head: 6 });
        d.toggle(Mark::Bold);
    });
    w.snapshot(id, "Antes").unwrap();
    w.edit(id, |d| d.insert("mar", false));
    w.metadata(id, |d| d.notes = "texto privado".into())
        .unwrap();
    let b = w.begin_save().unwrap();
    opened.repository.save(&b).unwrap();
    w.finish_save(b.revision, Ok(()));
    let list = opened.repository.versions(id).unwrap();
    assert_eq!(list.len(), 1);
    let earlier = opened.repository.version(id, list[0].id).unwrap();
    assert!(earlier.style_at(3).has(Mark::Bold));
    w.restore_version(id, earlier).unwrap();
    let b = w.begin_save().unwrap();
    opened.repository.save(&b).unwrap();
    w.finish_save(b.revision, Ok(()));
    assert_eq!(opened.repository.versions(id).unwrap().len(), 2);
    drop(opened.repository);
    let mut reopened = lib.open(&path).unwrap();
    assert_eq!(reopened.snapshot_counts.get(&id), Some(&2));
    assert_eq!(reopened.body.text(), "El día 🌅");
    assert!(reopened.body.style_at(3).has(Mark::Bold));
    assert_eq!(
        reopened.project.node(id).unwrap().details.notes,
        "texto privado"
    );
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    w.relocate(id, Location::end(Id::TRASH)).unwrap();
    w.purge(id).unwrap();
    reopened.repository.save(&w.pending()).unwrap();
    assert_eq!(reopened.repository.versions(id).unwrap().len(), 0);
    assert_eq!(w.snapshot_count(id), 0);
    assert!(reopened.repository.load(id).is_err());
}

#[test]
fn failed_transaction_rolls_back_and_copy_contains_pending_changes() {
    let (dir, lib) = library();
    let path = dir.path().join("S.lun");
    let dest = dir.path().join("T.lun");
    let mut doc = lib.create(&path, "Original").unwrap();
    let mut w = Workspace::new(doc.project, doc.active, doc.body);
    w.edit(doc.active, |d| d.insert("Pendiente", true));
    w.title("Copia").unwrap();
    let mut invalid = w.pending();
    invalid.bodies.push((Id::new(999), Document::default()));
    assert!(doc.repository.save(&invalid).is_err());
    assert!(doc.repository.load(doc.active).unwrap().is_empty());
    doc.repository.copy(&dest, &w.pending()).unwrap();
    assert!(matches!(
        doc.repository.copy(&dest, &w.pending()),
        Err(Failure::Exists)
    ));
    let copy = lib.open(&dest).unwrap();
    assert_eq!(copy.body.text(), "Pendiente");
    assert_eq!(copy.project.title(), "Copia");
    drop(doc.repository);
    assert_eq!(lib.open(&path).unwrap().project.title(), "Original");
}

#[test]
fn reject_foreign_and_future_files_without_touching_them() {
    let (dir, lib) = library();
    let p = dir.path().join("otro.lun");
    fs::write(&p, b"no es un proyecto").unwrap();
    assert!(lib.open(&p).is_err());
    assert!(lib.create(&p, "nuevo").is_err());
    assert_eq!(fs::read(&p).unwrap(), b"no es un proyecto");
    let future = dir.path().join("futuro.lun");
    drop(lib.create(&future, "Futuro").unwrap());
    Connection::open(&future)
        .unwrap()
        .execute_batch("PRAGMA user_version=99")
        .unwrap();
    let before = fs::read(&future).unwrap();
    assert!(matches!(lib.open(&future), Err(Failure::Future)));
    assert_eq!(fs::read(&future).unwrap(), before);

    let wrong_encoding = dir.path().join("utf16.lun");
    let db = Connection::open(&wrong_encoding).unwrap();
    db.execute_batch("PRAGMA encoding='UTF-16le';").unwrap();
    db.execute_batch(include_str!("../src/schema.sql")).unwrap();
    drop(db);
    let before = fs::read(&wrong_encoding).unwrap();
    assert!(matches!(lib.open(&wrong_encoding), Err(Failure::Corrupt)));
    assert_eq!(fs::read(&wrong_encoding).unwrap(), before);
}

#[test]
fn compile_filters_research_trash_and_exclusions_and_escapes_html() {
    let (dir, lib) = library();
    let mut book = lib.example().unwrap();
    let mut w = Workspace::new(book.project, book.active, book.body);
    let a = w.add(Id::MANUSCRIPT, Kind::Text, "<script>").unwrap();
    w.edit(a, |d| d.insert("<ola> & azul", false));
    let b = w.add(Id::MANUSCRIPT, Kind::Text, "EXCLUIDO").unwrap();
    w.metadata(b, |d| d.compile = false).unwrap();
    let c = w.add(Id::MANUSCRIPT, Kind::Text, "DESCARTADO").unwrap();
    w.relocate(c, Location::end(Id::TRASH)).unwrap();
    book.repository.save(&w.pending()).unwrap();
    for (fmt, filename) in [
        (Output::Plain, "a.txt"),
        (Output::Markdown, "a.md"),
        (Output::Html, "a.html"),
    ] {
        let file = dir.path().join(filename);
        book.repository.export(&file, fmt).unwrap();
        let s = fs::read_to_string(&file).unwrap();
        assert!(s.contains("El faro dormido"));
        assert!(
            !s.contains("EXCLUIDO") && !s.contains("DESCARTADO") && !s.contains("Mapa de la isla")
        );
        if fmt == Output::Html {
            assert!(s.contains("&lt;ola&gt; &amp; azul") && !s.contains("<script>"));
            assert!(s.contains("<em>Vuelve"));
        }
        assert!(matches!(
            book.repository.export(&file, fmt),
            Err(Failure::Exists)
        ));
    }
    assert_eq!(
        book.repository.search("TRANsBORDADOR").unwrap()[0].id,
        book.active
    );
    assert!(book.repository.search("descartado").unwrap().is_empty());
}

#[test]
fn empty_and_large_imports_are_safe_and_preserve_encoding() {
    let (dir, lib) = library();
    let source = dir.path().join("cuento.txt");
    let text = "Vera contó doce olas y guardó la última en su libreta azul.\r\n".repeat(4167);
    fs::write(&source, &text).unwrap();
    let book = lib.import(&source, &dir.path().join("cuento.lun")).unwrap();
    assert_eq!(book.body.text(), text.replace("\r\n", "\n"));
    assert_eq!(book.body.words(), 12 * 4167);
    assert_eq!(fs::read_to_string(&source).unwrap(), text);
    fs::write(&source, "").unwrap();
    assert!(
        lib.import(&source, &dir.path().join("vacío.lun"))
            .unwrap()
            .body
            .is_empty()
    );
}

#[test]
fn openwriting_import_is_read_only_and_translates_basic_marks() {
    let (dir, lib) = library();
    let source = dir.path().join("origen.lun");
    let manifest = serde_json::json!({"formatVersion":1,"format":"openwriting.project","title":"Agua","roots":[
        {"id":"d","rootRole":"draft","kind":"folder","children":[
            {"id":"a","kind":"text","title":"Noche","metadata":{"notes":"Prueba"},"children":[]}]},
        {"id":"r","rootRole":"research","kind":"folder","children":[]},
        {"id":"t","rootRole":"trash","kind":"folder","children":[]}]});
    let delta = serde_json::json!({"formatVersion":1,"itemId":"a","ops":[{"insert":"Río","attributes":{"italic":true}},{"insert":"\n"}]});
    {
        let db = Connection::open(&source).unwrap();
        db.execute_batch(
            "PRAGMA application_id=0x4c554e41; PRAGMA user_version=2;
            CREATE TABLE manifest(id INTEGER PRIMARY KEY,json TEXT);
            CREATE TABLE documents(item_id TEXT PRIMARY KEY,json TEXT);
            CREATE TABLE snapshots(item_id TEXT,json TEXT);",
        )
        .unwrap();
        db.execute("INSERT INTO manifest VALUES(1,?1)", [manifest.to_string()])
            .unwrap();
        db.execute("INSERT INTO documents VALUES('a',?1)", [delta.to_string()])
            .unwrap();
    }
    let before = fs::read(&source).unwrap();
    assert!(matches!(lib.open(&source), Err(Failure::Legacy)));
    let imported = lib
        .import(&source, &dir.path().join("destino.lun"))
        .unwrap();
    assert_eq!(imported.body.text(), "Río");
    assert!(imported.body.style_at(1).has(Mark::Italic));
    assert_eq!(
        imported
            .project
            .node(imported.active)
            .unwrap()
            .details
            .notes,
        "Prueba"
    );
    assert_eq!(fs::read(&source).unwrap(), before);
}

#[test]
fn project_search_keeps_the_same_unicode_preview_after_saving() {
    let (dir, lib) = library();
    let mut opened = lib.create(&dir.path().join("Texto.lun"), "Texto").unwrap();
    let id = opened.active;
    let mut w = Workspace::new(opened.project, id, opened.body);
    let prefix = "Un río 🌔.\n".repeat(500);
    let passage = "İñigo cruzó\nel PUENTE";
    w.edit(id, |d| {
        d.insert(&format!("{prefix}{passage} al alba."), false)
    });
    let batch = w.pending();
    let term = "i\u{307}ñigo cruzó\nel puente";
    let pending = opened.repository.search_with(term, Some(&batch)).unwrap();
    opened.repository.save(&batch).unwrap();
    let stored = opened.repository.search(term).unwrap();
    for hits in [&pending, &stored] {
        assert_eq!(hits.len(), 1);
        let hit = &hits[0];
        assert_eq!(hit.id, id);
        assert_eq!(hit.offset, Some(prefix.chars().count()));
        assert_eq!(hit.length, passage.chars().count());
        assert_eq!(
            &hit.preview[hit.highlight.clone().unwrap()],
            "İñigo cruzó el PUENTE"
        );
    }
    assert_eq!(pending[0].preview, stored[0].preview);
}

#[test]
fn project_search_overlays_unsaved_edits_and_tree_moves() {
    let (_dir, lib) = library();
    let opened = lib.example().unwrap();
    let id = opened.active;
    let mut w = Workspace::new(opened.project, id, opened.body);
    w.edit(id, |d| {
        d.select(Selection {
            anchor: 0,
            head: d.body().len(),
        });
        d.insert("İñigo 🌔 Puente", false);
    });
    let next = w.add(Id::RESEARCH, Kind::Text, "Casa").unwrap();
    w.metadata(next, |d| d.notes = "Un puente".into()).unwrap();
    let hits = opened
        .repository
        .search_with("PUENTE", Some(&w.pending()))
        .unwrap();
    assert!(
        hits.iter()
            .any(|h| h.id == id && h.offset == Some(8) && h.length == 6)
    );
    assert!(hits.iter().any(|h| h.id == next && h.offset.is_none()));
    let sensitive = lunita_domain::Query::compile(
        r"Pue(?:nte|rta)",
        lunita_domain::SearchOptions {
            case_sensitive: true,
            whole_word: true,
            regex: true,
        },
    )
    .unwrap();
    let matches = opened
        .repository
        .search_query(&sensitive, Some(&w.pending()))
        .unwrap();
    let hit = matches.iter().find(|h| h.id == id).unwrap();
    assert_eq!((hit.offset, hit.length), (Some(8), 6));
    assert_eq!(&hit.preview[hit.highlight.clone().unwrap()], "Puente");
    assert!(!matches.iter().any(|h| h.id == next));
    let metadata = hits.iter().find(|h| h.id == next).unwrap();
    assert_eq!(
        &metadata.preview[metadata.highlight.clone().unwrap()],
        "puente"
    );

    w.relocate(next, Location::end(Id::TRASH)).unwrap();
    let hits = opened
        .repository
        .search_with("PUENTE", Some(&w.pending()))
        .unwrap();
    assert!(!hits.iter().any(|h| h.id == next));
    assert!(w.is_dirty());
}

#[test]
fn recents_are_bounded_removable_and_do_not_open_any_manuscript() {
    use lunita_application::{Bookmark, Preferences};
    let (dir, lib) = library();
    let mut p = Preferences::default();
    for i in 0..12 {
        p.update_bookmark(Bookmark {
            path: dir.path().join(format!("Isla {i}.lun")),
            title: format!("Isla {i}"),
            words: i * 500,
            goal: 20000,
            active: Id::new(100 + i as u64),
            selection: Selection {
                head: 20,
                anchor: 25,
            },
            expanded: vec![Id::MANUSCRIPT, Id::new(99)],
        });
    }
    assert_eq!(p.recent.len(), 8);
    assert_eq!(p.bookmarks.len(), 8);
    lib.save_preferences(&p).unwrap();
    let mut reopened = lib.preferences().unwrap();
    assert_eq!(p, reopened);
    let recent = reopened.recent[0].clone();
    assert_eq!(reopened.bookmark(&recent).unwrap().title, "Isla 11");
    reopened.forget(&recent);
    lib.save_preferences(&reopened).unwrap();
    assert_eq!(lib.preferences().unwrap().bookmark(&recent), None);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn templates_open_on_the_first_editable_page_without_placeholder_text() {
    use lunita_domain::Template;
    let (dir, lib) = library();
    for (i, (template, scene_count, research_count)) in [
        (Template::Blank, 1, 0),
        (Template::Novel, 1, 2),
        (Template::Story, 3, 0),
    ]
    .into_iter()
    .enumerate()
    {
        let path = dir.path().join(format!("{i}.lun"));
        let book = lib.create_from(&path, "Al otro lado", template).unwrap();
        let project = &book.project;
        assert_eq!(book.body.len(), 0);
        assert_eq!(project.words(), 0);
        assert_eq!(project.title(), "Al otro lado");
        assert_eq!(project.root(book.active), Some(Id::MANUSCRIPT));
        assert!(!project.node(book.active).unwrap().is_folder());
        assert_eq!(
            project
                .subtree(Id::MANUSCRIPT)
                .into_iter()
                .filter(|&id| !project.node(id).unwrap().is_folder())
                .count(),
            scene_count
        );
        assert_eq!(
            project.node(Id::RESEARCH).unwrap().children.len(),
            research_count
        );
        drop(book);
        assert!(matches!(
            lib.create(&path, "Otra historia"),
            Err(Failure::Exists)
        ));
        assert_eq!(lib.open(&path).unwrap().project.title(), "Al otro lado");
    }
}

#[test]
fn importing_rtf_creates_a_separate_editable_file_and_leaves_the_original() {
    let (dir, lib) = library();
    let original = dir.path().join("Niebla.rtf");
    let destination = dir.path().join("Niebla.lun");
    let data = br"{\rtf1\ansi{\b Niebla}\par El d\'eda gris.\par}";
    fs::write(&original, data).unwrap();
    let opened = lib.import(&original, &destination).unwrap();
    assert_eq!(opened.body.text(), "Niebla\nEl día gris.");
    assert!(opened.body.style_at(2).has(Mark::Bold));
    assert!(!opened.body.style_at(7).has(Mark::Bold));
    assert_eq!(data, fs::read(&original).unwrap().as_slice());
    assert!(matches!(
        lib.import(&original, &destination),
        Err(Failure::Exists)
    ));
}

#[test]
fn large_utf8_edits_and_snapshots_are_published_as_complete_text() {
    let (dir, lib) = library();
    let path = dir.path().join("Verano.lun");
    let mut project = lib.create(&path, "Verano").unwrap();
    let id = project.active;
    let mut workspace = Workspace::new(project.project, id, project.body);
    let original = "Inés 🧑🏻‍🚀\n胡同\u{0}a\u{301}… ".repeat(25_000);
    workspace.edit(id, |d| {
        d.insert(&original, false);
        d.select(Selection { anchor: 0, head: 4 });
        d.toggle(Mark::Italic);
    });
    workspace.snapshot(id, "Original").unwrap();
    let save = workspace.begin_save().unwrap();
    project.repository.save(&save).unwrap();
    workspace.finish_save(save.revision, Ok(()));
    workspace.edit(id, |d| d.insert("Vera", false));
    project
        .repository
        .save(&workspace.begin_save().unwrap())
        .unwrap();
    drop(project.repository);
    let reopened = lib.open(&path).unwrap();
    assert_eq!(reopened.body.text(), original.replacen("Inés", "Vera", 1));
    let version = reopened.repository.versions(id).unwrap().remove(0);
    let doc = reopened.repository.version(id, version.id).unwrap();
    assert_eq!(doc.text(), original);
    assert!(doc.style_at(1).has(Mark::Italic));
    drop(reopened);
    let db = Connection::open(&path).unwrap();
    let bad_rows: usize = db.query_row(
        "SELECT count(*) FROM (SELECT text FROM bodies UNION ALL SELECT text FROM versions) WHERE typeof(text) != 'text'",
        [], |r| r.get(0)
    ).unwrap();
    assert_eq!(bad_rows, 0);
    let integrity: String = db
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .unwrap();
    assert_eq!(integrity, "ok");
}

#[test]
fn failed_large_save_keeps_previous_body_and_versions_and_can_be_retried() {
    let (dir, lib) = library();
    let path = dir.path().join("Borrador.lun");
    let mut file = lib.create(&path, "Borrador").unwrap();
    let id = file.active;
    let mut work = Workspace::new(file.project, id, file.body);
    let initial = "Brisa 🌊 — ".repeat(30_000);
    work.edit(id, |draft| draft.insert(&initial, false));
    work.snapshot(id, "Primera").unwrap();
    let batch = work.begin_save().unwrap();
    file.repository.save(&batch).unwrap();
    work.finish_save(batch.revision, Ok(()));

    work.edit(id, |draft| draft.insert("Fin.", false));
    work.snapshot(id, "Segunda").unwrap();
    let batch = work.begin_save().unwrap();
    let mut broken = batch.clone();
    // Break the last foreign key after the new body and snapshot were written.
    let mut unknown = broken.captures[0].clone();
    unknown.item = Id::new(999);
    broken.captures.push(unknown);
    let err = file.repository.save(&broken).unwrap_err();
    work.finish_save(batch.revision, Err(err));
    assert_eq!(file.repository.load(id).unwrap().text(), initial);
    let versions = file.repository.versions(id).unwrap();
    assert_eq!(versions.len(), 1);
    assert_eq!(
        file.repository.version(id, versions[0].id).unwrap().text(),
        initial
    );

    let retry = work.begin_save().unwrap();
    file.repository.save(&retry).unwrap();
    work.finish_save(retry.revision, Ok(()));
    drop(file.repository);
    let reopened = lib.open(&path).unwrap();
    assert_eq!(reopened.body.text(), format!("{initial}Fin."));
    assert_eq!(reopened.repository.versions(id).unwrap().len(), 2);
}

#[test]
fn an_external_lock_never_loses_changes_or_publishes_an_incomplete_copy() {
    let (dir, lib) = library();
    let path = dir.path().join("Original.lun");
    let copy = dir.path().join("Copia.lun");
    let mut doc = lib.create(&path, "Original").unwrap();
    let id = doc.active;
    let mut w = Workspace::new(doc.project, id, doc.body);
    w.edit(id, |d| d.insert("La luz sigue encendida.", false));
    w.snapshot(id, "Primera versión").unwrap();
    let blocker = Connection::open(&path).unwrap();
    blocker.execute_batch("BEGIN EXCLUSIVE").unwrap();
    let batch = w.begin_save().unwrap();
    let failure = doc.repository.save(&batch).unwrap_err();
    assert!(failure.to_string().contains("archivo está en uso"));
    w.finish_save(batch.revision, Err(failure));
    let failure = doc.repository.copy(&copy, &w.pending()).unwrap_err();
    assert!(failure.to_string().contains("archivo está en uso"));
    assert!(!copy.exists());
    assert!(w.is_dirty());

    // A reserved write lock still permits reading and rescuing pending edits.
    blocker.execute_batch("ROLLBACK; BEGIN IMMEDIATE").unwrap();
    doc.repository.copy(&copy, &w.pending()).unwrap();
    let rescued = lib.open(&copy).unwrap();
    assert_eq!(rescued.body.text(), "La luz sigue encendida.");
    assert_eq!(rescued.snapshot_counts[&id], 1);
    assert!(doc.repository.load(id).unwrap().is_empty());
    assert!(w.is_dirty());

    blocker.execute_batch("ROLLBACK").unwrap();
    let batch = w.begin_save().unwrap();
    doc.repository.save(&batch).unwrap();
    w.finish_save(batch.revision, Ok(()));
    assert!(!w.is_dirty());
    drop(doc.repository);
    let saved = lib.open(&path).unwrap();
    assert_eq!(saved.body.text(), rescued.body.text());
    assert_eq!(saved.snapshot_counts[&id], 1);
}

#[test]
fn trash_survives_reopening_and_emptying_commits_or_rolls_back_as_a_unit() {
    let (dir, lib) = library();
    let path = dir.path().join("Borradores.lun");
    let mut file = lib.create(&path, "Bruma").unwrap();
    let keep = file.active;
    let mut book = Workspace::new(file.project, keep, file.body);
    book.edit(keep, |d| d.insert("Intacto", false));
    book.snapshot(keep, "Intacta").unwrap();
    let folder = book.add(Id::MANUSCRIPT, Kind::Folder, "Acto").unwrap();
    let scene = book.add(folder, Kind::Text, "Diario").unwrap();
    let note = book.add(Id::RESEARCH, Kind::Text, "Viajes").unwrap();
    for id in [folder, scene, note] {
        book.edit(id, |d| d.insert("Borrador", false));
        book.snapshot(id, "Descartable").unwrap();
    }
    book.relocate(folder, Location::end(Id::TRASH)).unwrap();
    book.relocate(note, Location::end(Id::TRASH)).unwrap();
    book.select(scene).unwrap();
    file.repository.save(&book.pending()).unwrap();
    drop(file.repository);

    let mut file = lib.open(&path).unwrap();
    assert_eq!(file.active, scene);
    assert_eq!(file.body.text(), "Borrador");
    let mut book =
        Workspace::new(file.project, scene, file.body).with_snapshot_counts(file.snapshot_counts);
    assert_eq!(
        book.purge_counts(Id::TRASH),
        PurgeCounts {
            items: 3,
            snapshots: 3,
            ..Default::default()
        }
    );
    assert!(!book.is_dirty());
    book.empty_trash().unwrap();
    let mut invalid = book.pending();
    invalid.bodies.push((Id::new(999), Document::default()));
    assert!(file.repository.save(&invalid).is_err());
    for id in [folder, scene, note] {
        assert_eq!(file.repository.load(id).unwrap().text(), "Borrador");
        assert_eq!(file.repository.versions(id).unwrap().len(), 1);
    }
    file.repository.save(&book.pending()).unwrap();
    drop(file.repository);

    let file = lib.open(&path).unwrap();
    assert_eq!(file.active, Id::TRASH);
    assert_eq!(file.project.subtree(Id::TRASH), [Id::TRASH]);
    for id in [folder, scene, note] {
        assert!(file.project.node(id).is_none());
        assert!(file.repository.load(id).is_err());
        assert!(file.repository.versions(id).unwrap().is_empty());
    }
    assert_eq!(file.repository.load(keep).unwrap().text(), "Intacto");
    assert_eq!(file.repository.versions(keep).unwrap().len(), 1);
    assert_eq!(file.project.words(), 1);
}

#[test]
fn legacy_trash_prose_is_protected_and_can_be_recovered_with_its_original_history() {
    use lunita_application::Capture;
    use lunita_domain::Draft;
    let (dir, lib) = library();
    let path = dir.path().join("Anterior.lun");
    let mut file = lib.create(&path, "Ayer").unwrap();
    let root = Id::TRASH;
    let mut draft = Draft::new(Document::from("Una carta"));
    draft.select(Selection { anchor: 0, head: 3 });
    draft.toggle(Mark::Italic);
    let body = draft.body().clone();
    file.project
        .update_counts(root, body.words(), body.len())
        .unwrap();
    file.project.details_mut(root).unwrap().notes = "Anotación".into();
    let mut old = Workspace::new(file.project, root, body.clone());
    old.relocate(file.active, Location::end(root)).unwrap();
    let mut batch = old.pending();
    batch.bodies.push((root, body));
    batch.captures.push(Capture {
        item: root,
        name: "A mano".into(),
        body: Document::from("Antes"),
    });
    file.repository.save(&batch).unwrap();
    drop(file.repository);

    let mut file = lib.open(&path).unwrap();
    let previous = file.repository.versions(root).unwrap().remove(0);
    let mut book =
        Workspace::new(file.project, root, file.body).with_snapshot_counts(file.snapshot_counts);
    assert!(book.has_trash_document());
    assert!(!book.is_dirty());
    assert_eq!(
        book.purge_counts(root),
        PurgeCounts {
            items: 1,
            snapshots: 0,
            ..Default::default()
        }
    );
    book.empty_trash().unwrap();
    let empty = book.begin_save().unwrap();
    file.repository.save(&empty).unwrap();
    assert_eq!(file.repository.load(root).unwrap().text(), "Una carta");
    let id = book.recover_trash_document().unwrap();
    book.finish_save(empty.revision, Ok(()));
    assert!(!book.has_trash_document());
    assert!(book.recover_trash_document().is_err());
    assert_eq!(book.snapshot_count(id), 1);
    assert_eq!(book.snapshot_count(root), 0);
    book.select(id).unwrap();
    let mut failed = book.begin_save().unwrap();
    failed.bodies.push((Id::new(999), Document::default()));
    let result = file.repository.save(&failed);
    assert!(result.is_err());
    book.finish_save(failed.revision, result);
    assert_eq!(file.repository.versions(root).unwrap().len(), 1);
    assert_eq!(file.repository.load(root).unwrap().text(), "Una carta");
    let retry = book.begin_save().unwrap();
    file.repository.save(&retry).unwrap();
    book.finish_save(retry.revision, Ok(()));
    assert!(book.pending().recovered_trash.is_none());
    drop(file.repository);

    let file = lib.open(&path).unwrap();
    assert_eq!(file.active, id);
    assert_eq!(file.project.root(id), Some(Id::RESEARCH));
    assert_eq!(file.project.node(id).unwrap().details.notes, "Anotación");
    assert_eq!(file.body.text(), "Una carta");
    assert!(file.body.style_at(0).has(Mark::Italic));
    assert_eq!(file.project.words(), 0);
    let history = file.repository.versions(id).unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].id, previous.id);
    assert_eq!(history[0].created, previous.created);
    assert_eq!(
        file.repository.version(id, previous.id).unwrap().text(),
        "Antes"
    );
    assert!(file.repository.versions(root).unwrap().is_empty());
    assert!(file.repository.load(root).unwrap().is_empty());
    assert!(file.project.node(root).unwrap().details.notes.is_empty());
}

#[test]
fn story_words_follow_copies_and_retry_but_ignores_never_enter_the_file() {
    let (dir, lib) = library();
    let src = dir.path().join("Nombres.lun");
    let copy = dir.path().join("Nombres 2.lun");
    let mut file = lib.create(&src, "Nombres").unwrap();
    let mut w = Workspace::new(file.project, file.active, file.body);
    assert!(w.ignore_word("Lumeria").unwrap());
    assert!(!w.is_dirty());
    assert!(w.learn_word("Íñigo").unwrap());
    assert!(!w.learn_word("íÑIGO").unwrap());
    let mut invalid = w.begin_save().unwrap();
    invalid.bodies.push((Id::new(999), Document::default()));
    let result = file.repository.save(&invalid);
    assert!(result.is_err());
    w.finish_save(invalid.revision, result);
    assert!(w.is_dirty());
    let db = Connection::open(&src).unwrap();
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM sqlite_schema WHERE name='vocabulary'",
            [],
            |r| r.get::<_, usize>(0)
        )
        .unwrap(),
        0
    );
    let batch = w.begin_save().unwrap();
    w.learn_word("Áurelyn").unwrap();
    file.repository.save(&batch).unwrap();
    w.finish_save(batch.revision, Ok(()));
    assert!(w.is_dirty());
    file.repository.copy(&copy, &w.pending()).unwrap();
    assert_eq!(
        lib.open(&copy)
            .unwrap()
            .project
            .vocabulary()
            .words()
            .collect::<Vec<_>>(),
        ["Áurelyn", "Íñigo"]
    );
    assert!(w.forget_word("Íñigo"));
    assert!(!w.forget_word("Íñigo"));
    let batch = w.begin_save().unwrap();
    file.repository.save(&batch).unwrap();
    w.finish_save(batch.revision, Ok(()));
    assert!(w.pending().vocabulary.is_none());
    drop(file.repository);
    let mut reopened = lib.open(&src).unwrap();
    let names = reopened.project.vocabulary();
    assert_eq!(names.words().collect::<Vec<_>>(), ["Áurelyn"]);
    assert!(!names.contains("Lumeria"));
    assert!(names.contains("a\u{301}urelyn"));
    assert_eq!(
        db.query_row("PRAGMA user_version", [], |r| r.get::<_, usize>(0))
            .unwrap(),
        1
    );
    assert_eq!(
        db.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
            .unwrap(),
        "ok"
    );
    let mut w = Workspace::new(reopened.project, reopened.active, reopened.body);
    assert!(w.forget_word("Áurelyn"));
    reopened.repository.save(&w.pending()).unwrap();
    drop(reopened.repository);
    assert_eq!(
        lib.open(&src).unwrap().project.vocabulary().words().len(),
        0
    );
}

#[test]
fn proofreading_preferences_preserve_old_files_and_require_opt_in_to_change_text() {
    let (dir, lib) = library();
    let mut preferences = lib.preferences().unwrap();
    assert!(preferences.spelling && preferences.view_bar && !preferences.inspector);
    preferences.view_bar = false;
    assert!(!preferences.autocorrect);
    preferences.spelling = false;
    preferences.autocorrect = true;
    preferences.dark = true;
    lib.save_preferences(&preferences).unwrap();
    assert_eq!(lib.preferences().unwrap(), preferences);
    let path = dir.path().join("config/preferencias.json");
    let mut old: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert!(!lib.preferences().unwrap().view_bar);
    old.as_object_mut().unwrap().remove("view_bar");
    old.as_object_mut().unwrap().remove("spelling");
    old.as_object_mut().unwrap().remove("autocorrect");
    fs::write(&path, serde_json::to_vec(&old).unwrap()).unwrap();
    let prefs = lib.preferences().unwrap();
    assert!(prefs.dark && prefs.spelling && !prefs.autocorrect && prefs.view_bar);
}
