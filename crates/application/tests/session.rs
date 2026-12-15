use lunita_application::{Failure, SaveState, Workspace};
use lunita_domain::{Document, Id, Kind, Location, Project, Selection};

fn story() -> (Workspace, Id, Id) {
    let mut p = Project::new("Diciembre").unwrap();
    let a = p.add(Id::MANUSCRIPT, Kind::Text, "Primero").unwrap();
    let b = p.add(Id::MANUSCRIPT, Kind::Text, "Segundo").unwrap();
    (Workspace::new(p, a, Document::default()), a, b)
}

#[test]
fn old_save_cannot_clear_newer_edits() {
    let (mut w, a, _) = story();
    w.edit(a, |d| d.insert("La casa", false));
    let batch = w.begin_save().unwrap();
    assert_eq!(w.state(), SaveState::Saving);
    w.edit(a, |d| d.insert(" azul", false));
    assert!(w.begin_save().is_none());
    assert_eq!(batch.bodies[0].1.text(), "La casa");
    w.finish_save(batch.revision, Ok(()));
    assert_eq!(w.state(), SaveState::Modified);
    let next = w.begin_save().unwrap();
    w.finish_save(batch.revision, Ok(()));
    assert_eq!(w.state(), SaveState::Saving);
    assert_eq!(next.bodies[0].1.text(), "La casa azul");
    w.finish_save(next.revision, Ok(()));
    assert_eq!(w.state(), SaveState::Saved);
    assert!(w.pending().bodies.is_empty());
}

#[test]
fn storage_failure_preserves_text_for_retry_or_copy() {
    let (mut w, a, b) = story();
    w.edit(a, |d| d.insert("Conservar.", false));
    w.snapshot(a, "Primera versión").unwrap();
    let batch = w.begin_save().unwrap();
    w.finish_save(batch.revision, Err(Failure::Message("Sin espacio".into())));
    assert_eq!(w.state(), SaveState::Error("Sin espacio"));
    assert_eq!(w.pending().captures.len(), 1);
    w.select(b).unwrap();
    assert_eq!(w.pending().bodies[0].1.text(), "Conservar.");
    let retry = w.begin_save().unwrap();
    w.finish_save(retry.revision, Ok(()));
    assert_eq!(w.state(), SaveState::Saved);
}

#[test]
fn delayed_results_cannot_replace_a_different_selection_or_its_text() {
    let (mut w, a, b) = story();
    let stale = w.select(b).unwrap().unwrap();
    w.select(a).unwrap();
    let current = w.select(b).unwrap().unwrap();
    assert!(!w.loaded(stale, Document::from("ayer")));
    assert!(w.loaded(current, Document::from("hoy")));
    w.edit(b, |d| d.insert("Aquí ", false));
    assert!(!w.loaded(current, Document::from("después")));
    assert_eq!(w.current().unwrap().body().text(), "Aquí hoy");
}

#[test]
fn bounded_cache_pins_unsaved_text_and_remembers_cursor() {
    let (mut w, a, b) = story();
    w.edit(a, |d| d.insert("pendiente", false));
    let request = w.select(b).unwrap().unwrap();
    w.loaded(request, Document::from("regresar"));
    w.edit(b, |d| d.select(Selection::caret(3)));
    let bulk = "luna ".repeat(30_000);
    let large = Document::from(bulk.as_str());
    let mut ids = vec![];
    for _ in 0..100 {
        ids.push(w.add(Id::MANUSCRIPT, Kind::Text, "Escena").unwrap());
    }
    let batch = w.begin_save().unwrap();
    w.edit(a, |d| d.insert(" aún", false));
    w.finish_save(batch.revision, Ok(()));
    for _ in 0..2 {
        for &id in &ids {
            if let Some(request) = w.select(id).unwrap() {
                assert!(w.loaded(request, large.clone()));
            }
            assert!(w.cached() <= 64);
        }
    }
    assert_eq!(w.draft(a).unwrap().body().text(), "pendiente aún");
    let request = w.select(b).unwrap().unwrap();
    w.loaded(request, Document::from("regresar"));
    assert_eq!(w.current().unwrap().selection().head, 3);
}

#[test]
fn snapshots_capture_previous_text_and_structure_operations_do_not_rewind_writing() {
    let (mut w, a, _) = story();
    w.relocate(a, Location::end(Id::RESEARCH)).unwrap();
    w.edit(a, |d| d.insert("nuevo", false));
    w.undo_move().unwrap();
    assert_eq!(w.project().words(), 1);
    w.restore_version(a, Document::from("vieja versión"))
        .unwrap();
    let batch = w.begin_save().unwrap();
    assert_eq!(batch.captures[0].body.text(), "nuevo");
    assert_eq!(batch.bodies[0].1.text(), "vieja versión");
    w.finish_save(batch.revision, Ok(()));
    w.edit(a, |d| d.undo());
    assert_eq!(w.current().unwrap().body().text(), "nuevo");
}

#[test]
fn snapshot_counts_follow_committed_batches_even_after_a_retry() {
    let (story, scene, other) = story();
    let mut w = story.with_snapshot_counts([(scene, 4)].into());
    w.snapshot(scene, "Antes de editar").unwrap();
    let failed = w.begin_save().unwrap();
    w.finish_save(failed.revision, Err(Failure::Disconnected));
    assert_eq!(w.snapshot_count(scene), 4);
    let retry = w.begin_save().unwrap();
    w.snapshot(scene, "Revisión").unwrap();
    w.finish_save(retry.revision, Ok(()));
    assert_eq!(w.snapshot_count(scene), 5);
    assert_eq!(w.snapshot_count(other), 0);
    let next = w.begin_save().unwrap();
    w.finish_save(next.revision, Ok(()));
    assert_eq!(w.snapshot_count(scene), 6);
    w.relocate(scene, Location::end(Id::TRASH)).unwrap();
    assert_eq!(w.snapshot_count(scene), 6);
    w.purge(scene).unwrap();
    assert_eq!(w.snapshot_count(scene), 0);
}

#[test]
fn section_totals_follow_edits_moves_and_undo_without_rebuilding_the_view_for_notes() {
    let (mut w, a, _) = story();
    let part = w.add(Id::MANUSCRIPT, Kind::Folder, "La isla").unwrap();
    let tree = w.tree_revision();
    assert_eq!(w.section(part).unwrap().words, 0);
    w.edit(a, |d| d.insert("La luz vuelve", false));
    w.metadata(a, |d| {
        d.goal = 100;
        d.notes = "Final".into();
    })
    .unwrap();
    assert_eq!(w.tree_revision(), tree);
    assert_eq!(w.section(Id::MANUSCRIPT).unwrap().words, 3);
    assert_eq!(w.section(Id::MANUSCRIPT).unwrap().goal, 100);
    w.relocate(a, Location::end(part)).unwrap();
    assert!(w.tree_revision() > tree);
    assert_eq!(w.section(part).unwrap().words, 3);
    w.metadata(a, |d| d.goal = 150).unwrap();
    assert_eq!(w.section(part).unwrap().goal, 150);
    w.edit(a, |d| d.insert(" al fin", false));
    assert_eq!(w.section(part).unwrap().words, 5);
    w.undo_move().unwrap();
    assert_eq!(w.section(part).unwrap().words, 0);
    assert!(w.section(a).is_none());
}

#[test]
fn scene_numbers_use_manuscript_order_across_folders_and_follow_moves() {
    let (mut w, a, b) = story();
    let part = w
        .add(Id::MANUSCRIPT, Kind::Folder, "Primera parte")
        .unwrap();
    let c = w.add(part, Kind::Text, "Dentro").unwrap();
    assert_eq!(w.scene_number(part), None);
    assert_eq!(w.scene_number(c), Some(3));
    w.relocate(a, Location::end(part)).unwrap();
    assert_eq!(w.scene_number(b), Some(1));
    assert_eq!(w.scene_number(c), Some(2));
    assert_eq!(w.scene_number(a), Some(3));
    w.relocate(part, Location::end(Id::RESEARCH)).unwrap();
    assert_eq!(w.scene_number(a), None);
    w.undo_move().unwrap();
    assert_eq!(w.scene_number(a), Some(3));
}
