use lunita_application::{Failure, Library, Workspace};
use lunita_domain::{Day, Draft, Id, Kind, Location};
use lunita_storage::LocalLibrary;
use rusqlite::Connection;

#[test]
fn retries_day_boundaries_and_undo_do_not_double_count() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    let lib = LocalLibrary::new(p.join("conf"), p.join("data"), p.into());
    let path = p.join("Marea.lun");
    let mut book = lib.create(&path, "Marea").unwrap();
    let scene = book.active;
    let mut w = Workspace::new(book.project, scene, book.body);
    let friday = Day::constant(2027, 1, 1);
    let thursday = friday.yesterday().unwrap();
    w.daily_goal(750);
    w.edit_on(scene, || thursday, |d| d.insert("Uno dos tres. ", false));
    assert_eq!(w.session_net(), 3);
    let first = w.begin_save().unwrap();
    w.edit_on(scene, || friday, |d| d.insert("Mar de invierno.", false));
    book.repository.save(&first).unwrap();
    w.finish_save(first.revision, Ok(()));
    let second = w.begin_save().unwrap();
    assert_eq!(second.days, vec![(friday, 3)]);
    w.finish_save(second.revision, Err(Failure::Disconnected));
    let retry = w.begin_save().unwrap();
    book.repository.save(&retry).unwrap();
    w.finish_save(retry.revision, Ok(()));
    w.edit_on(scene, || friday, Draft::undo);
    assert_eq!(w.pending().days, vec![(friday, 0)]);
    w.edit_on(scene, || friday, Draft::undo);
    assert_eq!(w.session_net(), 0);
    let copy = p.join("Copia.lun");
    book.repository.copy(&copy, &w.pending()).unwrap();
    let saved = lib.open(&copy).unwrap();
    assert_eq!(saved.project.progress().net(thursday), 3);
    assert_eq!(saved.project.progress().net(friday), -3);
    assert_eq!(saved.project.progress().goal(), 750);
    w.edit_on(scene, || friday, Draft::redo);
    w.daily_goal(0);
    book.repository.save(&w.pending()).unwrap();
    drop(book.repository);
    let project = lib.open(&path).unwrap().project;
    assert_eq!(project.progress().goal(), 0);
    assert_eq!(
        project.progress().days().collect::<Vec<_>>(),
        vec![(thursday, 3)]
    );
}

#[test]
fn reference_material_rearranging_and_edits_inside_a_word_never_inflate_the_goal() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    let lib = LocalLibrary::new(p.join("config"), p.join("data"), p.into());
    let path = p.join("Libro.lun");
    let mut b = lib.create(&path, "Libro").unwrap();
    let scene = b.active;
    let mut w = Workspace::new(b.project, scene, b.body);
    let no_date = || panic!("the clock isn't needed for this edit");
    let research = w.add(Id::RESEARCH, Kind::Text, "La isla").unwrap();
    w.edit_on(research, no_date, |d| d.insert("Vera e Inés", false));
    w.relocate(research, Location::end(Id::MANUSCRIPT)).unwrap();
    w.relocate(research, Location::end(Id::TRASH)).unwrap();
    w.restore(research).unwrap();
    w.metadata(scene, |d| d.notes = "Escribir un final distinto".into())
        .unwrap();
    assert_eq!(w.session_net(), 0);
    assert!(w.pending().days.is_empty());
    b.repository.save(&w.pending()).unwrap();
    let db = Connection::open(&path).unwrap();
    let tables = db
        .query_row(
            "SELECT count(*) FROM sqlite_schema WHERE name LIKE 'writing_%'",
            [],
            |r| r.get::<_, u32>(0),
        )
        .unwrap();
    assert_eq!(tables, 0);
    w.edit_on(
        scene,
        || Day::constant(2027, 1, 1),
        |d| d.insert("Sol", true),
    );
    w.edit_on(scene, no_date, |d| d.insert("es", true));
    assert_eq!(w.session_net(), 1);
    assert_eq!(w.project().words(), 4);
    b.repository.save(&w.pending()).unwrap();
    drop(b.repository);
    db.execute("UPDATE writing_days SET day='2027-02-30'", [])
        .unwrap();
    assert!(matches!(lib.open(&path), Err(Failure::Corrupt)));
}
