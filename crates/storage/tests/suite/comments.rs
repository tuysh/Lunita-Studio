use lunita_application::{BackupKind, Failure, Library, Workspace};
use lunita_domain::{Id, Kind, Location, Selection};
use lunita_storage::LocalLibrary;
use rusqlite::Connection;
use tempfile::TempDir;

fn library() -> (TempDir, LocalLibrary) {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    let lib = LocalLibrary::new(p.join("conf"), p.join("data"), p.into());
    (dir, lib)
}

#[test]
fn comments_and_prose_share_a_revision_even_with_saves_in_flight() {
    let (dir, lib) = library();
    let path = dir.path().join("Libro.lun");
    let mut b = lib.create(&path, "Libro").unwrap();
    let scene = b.active;
    let mut w = Workspace::new(b.project, scene, b.body);
    assert!(w.comment(scene, 0..1, "mal").is_err());
    assert!(!w.is_dirty());
    w.edit(scene, |d| d.insert("Una isla.", false));
    let key = w.comment(scene, 4..8, "La llegada").unwrap();
    let first = w.begin_save().unwrap();
    w.edit(scene, |d| {
        d.select(Selection { anchor: 0, head: 0 });
        d.insert("🌙 ", false)
    });
    w.resolve_comment(scene, key, true).unwrap();
    w.edit_comment(scene, key, "¿Qué isla?").unwrap();
    assert_eq!(w.session_net(), w.project().words() as i64);
    b.repository.save(&first).unwrap();
    w.finish_save(first.revision, Ok(()));
    let batch = w.begin_save().unwrap();
    w.finish_save(batch.revision, Err(Failure::Disconnected));
    let retry = w.begin_save().unwrap();
    assert_eq!(retry.comments, batch.comments);
    assert_eq!(first.comments[0].1.get(key).unwrap().range(), Some(4..8));
    b.repository.save(&retry).unwrap();
    w.finish_save(retry.revision, Ok(()));
    let next = w.draft(scene).unwrap().body().len();
    w.edit(scene, |d| {
        d.select(Selection {
            anchor: next,
            head: next,
        });
        d.insert(" Un faro.", false)
    });
    b.repository.save(&w.pending()).unwrap();
    drop(b.repository);
    let saved = lib.open(&path).unwrap();
    let n = saved.project.comments(scene).unwrap().get(key).unwrap();
    assert!(n.resolved());
    assert_eq!(n.note(), "¿Qué isla?");
    assert_eq!(n.range(), Some(6..10));
    assert_eq!(saved.body.slice(n.range().unwrap()), "isla");
}

#[test]
fn detached_notes_can_be_reattached_and_recovered_but_purge_is_final() {
    let (dir, lib) = library();
    let path = dir.path().join("Libro.lun");
    let mut b = lib.create(&path, "Libro").unwrap();
    let scene = b.active;
    let mut w = Workspace::new(b.project, scene, b.body);
    w.edit(scene, |d| d.insert("Una isla.", false));
    let key = w.comment(scene, 4..8, "La llegada").unwrap();
    w.edit(scene, |d| {
        d.select(Selection { anchor: 3, head: 9 });
        d.insert(" playa.", false)
    });
    let copy = dir.path().join("Copia.lun");
    b.repository.copy(&copy, &w.pending()).unwrap();
    let copied = lib.open(&copy).unwrap();
    let note = copied.project.comments(scene).unwrap().get(key).unwrap();
    assert!(note.range().is_none());
    assert_eq!(note.excerpt(), "isla");
    let key = w.attach_comment(scene, key, 4..9).unwrap();
    w.add(Id::MANUSCRIPT, Kind::Text, "Segunda").unwrap();
    w.relocate(scene, Location::end(Id::TRASH)).unwrap();
    assert!(w.remove_comment(scene, key).is_err());
    let batch = w.begin_save().unwrap();
    b.repository.save(&batch).unwrap();
    w.finish_save(batch.revision, Ok(()));
    let backup = b.repository.backup(BackupKind::Manual).unwrap();
    let recovered = dir.path().join("Recuperada.lun");
    lib.recover(&backup.key, &recovered).unwrap();
    let mut project = lib.open(&recovered).unwrap().project;
    project.restore(scene).unwrap();
    let note = project.comments(scene).unwrap().get(key).unwrap();
    assert_eq!(note.excerpt(), "playa");
    assert_eq!(note.note(), "La llegada");
    w.purge(scene).unwrap();
    b.repository.save(&w.pending()).unwrap();
    drop(b.repository);
    let saved = lib.open(&path).unwrap();
    assert!(saved.project.comments(scene).is_none());
}

#[test]
fn legacy_writers_detach_offsets_without_destroying_notes_and_invalid_offsets_fail_closed() {
    let (dir, lib) = library();
    let path = dir.path().join("Libro.lun");
    let mut b = lib.create(&path, "Libro").unwrap();
    let scene = b.active;
    let mut w = Workspace::new(b.project, scene, b.body);
    w.edit(scene, |d| d.insert("Una isla.", false));
    let key = w.comment(scene, 4..8, "¿Cómo se llama?").unwrap();
    b.repository.save(&w.pending()).unwrap();
    drop(b.repository);
    let db = Connection::open(&path).unwrap();
    db.execute(
        "UPDATE bodies SET text='Ese mar. ' WHERE id=?1",
        [scene.get()],
    )
    .unwrap();
    let saved = lib.open(&path).unwrap();
    let n = saved.project.comments(scene).unwrap().get(key).unwrap();
    assert_eq!(n.range(), None);
    assert_eq!(n.note(), "¿Cómo se llama?");
    drop(saved);
    db.execute("UPDATE comments SET first=2,last=99999", [])
        .unwrap();
    assert!(matches!(lib.open(&path), Err(Failure::Corrupt)));
}
