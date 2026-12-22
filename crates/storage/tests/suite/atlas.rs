use lunita_application::{BackupKind, Failure, Library, Workspace};
use lunita_domain::{Category, Id, Kind, Location};
use lunita_storage::LocalLibrary;
use rusqlite::Connection;

fn library() -> (tempfile::TempDir, LocalLibrary) {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    let lib = LocalLibrary::new(p.join("conf"), p.join("data"), p.to_owned());
    (dir, lib)
}

#[test]
fn older_projects_get_an_atlas_on_first_use_and_edits_during_save_are_kept() {
    let (dir, lib) = library();
    let path = dir.path().join("Isla.lun");
    let mut book = lib.create(&path, "Isla").unwrap();
    let scene = book.active;
    let check = Connection::open(&path).unwrap();
    assert_eq!(
        check
            .query_row(
                "SELECT count(*) FROM sqlite_schema WHERE name LIKE 'atlas%'",
                [],
                |r| r.get::<_, usize>(0)
            )
            .unwrap(),
        0
    );
    let mut w = Workspace::new(book.project, scene, book.body);
    let profile = w.create_profile(Category::Character, "Vera").unwrap();
    w.metadata(profile, |d| d.notes = "Recuerda la carta.".into())
        .unwrap();
    w.link_scene(profile, scene, true).unwrap();
    let batch = w.begin_save().unwrap();
    w.classify(profile, Some(Category::Place)).unwrap();
    w.link_scene(profile, scene, false).unwrap();
    let first = batch.profiles[0].1.as_ref().unwrap();
    assert_eq!(first.category(), Category::Character);
    assert!(first.scenes().contains(&scene));
    book.repository.save(&batch).unwrap();
    w.finish_save(batch.revision, Ok(()));
    let retry = w.begin_save().unwrap();
    assert_eq!(retry.profiles.len(), 1);
    assert!(retry.nodes.is_empty());
    assert!(retry.bodies.is_empty());
    w.finish_save(retry.revision, Err(Failure::Disconnected));
    let batch = w.begin_save().unwrap();
    assert_eq!(retry.profiles, batch.profiles);
    book.repository.save(&batch).unwrap();
    w.finish_save(batch.revision, Ok(()));
    w.edit(scene, |d| d.insert("luz", false));
    assert!(w.pending().profiles.is_empty());
    drop(book.repository);
    let reopened = lib.open(&path).unwrap();
    let p = &reopened.project;
    assert_eq!(p.profile(profile).unwrap().category(), Category::Place);
    assert_eq!(p.node(profile).unwrap().details.notes, "Recuerda la carta.");
    assert_eq!(p.profiles_for(scene).count(), 0);
}

#[test]
fn removal_of_a_scene_cascades_and_removing_a_profile_keeps_its_prose() {
    let (dir, lib) = library();
    let path = dir.path().join("Mar.lun");
    let mut book = lib.create(&path, "Mar").unwrap();
    let scene = book.active;
    let mut w = Workspace::new(book.project, scene, book.body);
    let person = w.create_profile(Category::Character, "Inés").unwrap();
    w.edit(person, |d| d.insert("Café en el mercado.", false));
    w.link_scene(person, scene, true).unwrap();
    let another = w.add(Id::MANUSCRIPT, Kind::Text, "Otro día").unwrap();
    w.link_scene(person, another, true).unwrap();
    w.relocate(scene, Location::end(Id::TRASH)).unwrap();
    let batch = w.begin_save().unwrap();
    book.repository.save(&batch).unwrap();
    w.finish_save(batch.revision, Ok(()));
    w.purge(scene).unwrap();
    assert!(w.pending().profiles.is_empty());
    book.repository.save(&w.pending()).unwrap();
    drop(book.repository);
    let mut book = lib.open(&path).unwrap();
    assert_eq!(book.project.profile(person).unwrap().scenes().len(), 1);
    let mut w = Workspace::new(book.project, book.active, book.body);
    w.classify(person, None).unwrap();
    book.repository.save(&w.pending()).unwrap();
    drop(book.repository);
    let reopened = lib.open(&path).unwrap();
    assert_eq!(reopened.project.profiles().count(), 0);
    assert_eq!(
        reopened.repository.load(person).unwrap().text(),
        "Café en el mercado."
    );
}

#[test]
fn pending_copy_and_backup_both_preserve_links_even_after_a_temporary_move() {
    let (dir, lib) = library();
    let mut book = lib.example().unwrap();
    let scene = book.active;
    let mut w = Workspace::new(book.project, scene, book.body);
    let profile = w.create_profile(Category::Plot, "La despedida").unwrap();
    w.link_scene(profile, scene, true).unwrap();
    w.relocate(profile, Location::end(Id::TRASH)).unwrap();
    let copy = dir.path().join("Copia.lun");
    let recovered = dir.path().join("Archivo.lun");
    book.repository.copy(&copy, &w.pending()).unwrap();
    book.repository.save(&w.pending()).unwrap();
    let key = book.repository.backup(BackupKind::Manual).unwrap().key;
    lib.recover(&key, &recovered).unwrap();
    for path in [copy, recovered] {
        let mut project = lib.open(&path).unwrap().project;
        assert!(project.in_trash(profile));
        assert!(!project.profiles_for(scene).any(|id| id == profile));
        project.restore(profile).unwrap();
        assert!(project.profiles_for(scene).any(|id| id == profile));
    }
}

#[test]
fn an_incomplete_or_invalid_extension_is_not_silently_ignored() {
    let (_dir, lib) = library();
    let path = lib.example().unwrap().path;
    let db = Connection::open(&path).unwrap();
    db.execute_batch("PRAGMA foreign_keys=OFF; INSERT INTO atlas_scenes(profile,scene) VALUES (9990001,9990002);").unwrap();
    assert!(matches!(lib.open(&path), Err(Failure::Corrupt)));
    db.execute_batch("DROP TABLE atlas_scenes;").unwrap();
    assert!(matches!(lib.open(&path), Err(Failure::Corrupt)));
}
