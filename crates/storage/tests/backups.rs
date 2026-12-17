use lunita_application::{AUTOMATIC_LIMIT, BackupKind::*, Failure, Library, Workspace};
use lunita_storage::LocalLibrary;
use std::fs;
use tempfile::TempDir;

fn library() -> (TempDir, LocalLibrary) {
    let dir = TempDir::new().unwrap();
    let p = dir.path();
    let lib = LocalLibrary::new(p.join("conf"), p.join("data"), p.to_owned());
    (dir, lib)
}

#[test]
fn complete_story_recovered_to_a_new_project_without_the_original() {
    let (dir, lib) = library();
    let path = dir.path().join("Marea.lun");
    let key = {
        let mut book = lib.create(&path, "La marea 🌙").unwrap();
        let id = book.active;
        let mut w = Workspace::new(book.project, id, book.body);
        w.edit(id, |d| d.insert("Azul como el mar.", false));
        w.learn_word("Marelia").unwrap();
        w.metadata(id, |m| m.notes = "Notas de la autora".into())
            .unwrap();
        w.snapshot(id, "Primera versión").unwrap();
        book.repository.save(&w.pending()).unwrap();
        let copy = book.repository.backup(Manual).unwrap();
        assert_eq!(copy.words, 4);
        assert_eq!(copy.title, "La marea 🌙");
        assert_eq!(copy.source, path.canonicalize().unwrap());
        assert!(copy.bytes > 0);
        assert!(matches!(
            lib.recover(&copy.key, &path),
            Err(Failure::Exists)
        ));
        copy.key
    };
    fs::rename(&path, dir.path().join("original_trasladado.lun")).unwrap();
    let target = dir.path().join("Rescate.lun");
    lib.recover(&key, &target).unwrap();
    let recovered = lib.open(&target).unwrap();
    assert_eq!(recovered.body.text(), "Azul como el mar.");
    assert_eq!(
        recovered
            .project
            .node(recovered.active)
            .unwrap()
            .details
            .notes,
        "Notas de la autora"
    );
    assert_eq!(
        recovered
            .repository
            .versions(recovered.active)
            .unwrap()
            .len(),
        1
    );
    assert!(recovered.project.vocabulary().contains("Marelia"));
    lib.delete_backup(&key).unwrap();
    assert!(lib.backups(None).unwrap().entries.is_empty());
    assert!(target.exists());
}

#[test]
fn retention_is_per_source_and_leaves_manual_archives_alone() {
    let (dir, lib) = library();
    let a = lib.create(&dir.path().join("uno.lun"), "La marea").unwrap();
    let b = lib.create(&dir.path().join("dos.lun"), "La marea").unwrap();
    let manual = a.repository.backup(Manual).unwrap();
    let other = b.repository.backup(Automatic).unwrap();
    let old = a.repository.backup(Automatic).unwrap();
    for _ in 0..AUTOMATIC_LIMIT + 1 {
        a.repository.backup(Automatic).unwrap();
    }
    let a_only = lib.backups(Some(&a.path)).unwrap().entries;
    assert_eq!(a_only.len(), AUTOMATIC_LIMIT + 1);
    assert!(a_only.contains(&manual));
    assert!(!a_only.contains(&old));
    assert!(!a_only.contains(&other));
    assert!(lib.backups(None).unwrap().entries.contains(&other));
}

#[test]
fn invalid_records_and_external_files_cannot_be_opened_or_erased_as_backups() {
    let (dir, lib) = library();
    let a = lib.create(&dir.path().join("uno.lun"), "La marea").unwrap();
    let healthy = a.repository.backup(Manual).unwrap();
    let damaged = a.repository.backup(Manual).unwrap();
    let archive = lib.backup_dir().join(format!("lunita-{}.zip", damaged.key));
    fs::write(&archive, "archivo incompleto").unwrap();
    let to = dir.path().join("recuperada.lun");
    for key in ["../../uno.lun", &damaged.key, ""] {
        assert!(lib.delete_backup(key).is_err());
        assert!(lib.recover(key, &to).is_err());
        assert!(!to.exists());
    }
    let list = lib.backups(None).unwrap();
    assert_eq!(list.entries, [healthy]);
    assert_eq!(list.unreadable, 1);
    assert!(a.path.exists());
    assert!(archive.exists());
}
