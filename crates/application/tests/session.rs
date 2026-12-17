use lunita_application::{Failure, PurgeCounts, SaveState, Workspace};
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

#[test]
fn trash_is_read_only_but_selection_and_restore_work() {
    let (mut w, scene, _) = story();
    let folder = w.add(Id::MANUSCRIPT, Kind::Folder, "Acto").unwrap();
    w.relocate(scene, Location::end(folder)).unwrap();
    w.edit(scene, |d| d.insert("Nieve", false));
    w.relocate(folder, Location::end(Id::TRASH)).unwrap();
    let root = w.select(Id::TRASH).unwrap().unwrap();
    w.loaded(root, Document::default());
    let revision = w.revision();
    for id in [Id::TRASH, folder, scene] {
        assert!(!w.edit(id, |_| panic!("the callback must not run")));
        assert!(w.metadata(id, |_| panic!()).is_err());
        assert!(w.rename(id, "Otro nombre").is_err());
        assert!(w.add(id, Kind::Text, "Nuevo").is_err());
        assert!(w.snapshot(id, "No").is_err());
        assert!(w.restore_version(id, Document::default()).is_err());
    }
    w.set_selection(scene, Selection::caret(3));
    assert_eq!(w.draft(scene).unwrap().selection().head, 3);
    assert_eq!(w.draft(scene).unwrap().body().text(), "Nieve");
    assert_eq!(w.revision(), revision);
    w.restore(folder).unwrap();
    assert!(w.edit(scene, |d| d.insert("va", false)));
    assert_eq!(w.draft(scene).unwrap().body().text(), "Nievave");
}

#[test]
fn empty_trash_skips_noops_and_drops_pending_and_late_state_in_one_revision() {
    let (book, scene, other) = story();
    let mut w = book.with_snapshot_counts([(Id::TRASH, 2), (scene, 4)].into());
    assert!(w.empty_trash().unwrap().is_none());
    assert!(!w.is_dirty());
    w.edit(scene, |d| d.insert("Descartado", false));
    w.pin(scene, true);
    w.snapshot(scene, "A").unwrap();
    let saving = w.begin_save().unwrap();
    w.snapshot(scene, "B").unwrap();
    let kept = w.add(Id::RESEARCH, Kind::Text, "Diario").unwrap();
    w.snapshot(kept, "Mantener").unwrap();
    let part = w.add(Id::MANUSCRIPT, Kind::Folder, "Parte").unwrap();
    w.relocate(scene, Location::end(part)).unwrap();
    w.relocate(part, Location::end(Id::TRASH)).unwrap();
    w.relocate(other, Location::end(Id::TRASH)).unwrap();
    let stale = w.select(other).unwrap().unwrap();
    assert_eq!(w.purge_counts(Id::MANUSCRIPT), PurgeCounts::default());
    assert_eq!(
        w.purge_counts(part),
        PurgeCounts {
            items: 2,
            snapshots: 6,
            ..Default::default()
        }
    );
    assert_eq!(
        w.purge_counts(Id::TRASH),
        PurgeCounts {
            items: 3,
            snapshots: 6,
            ..Default::default()
        }
    );
    let revision = w.revision();
    let load = w.empty_trash().unwrap().unwrap();
    assert_eq!(w.revision(), revision + 1);
    assert!(!w.has_move());
    assert_eq!(w.selected(), Id::TRASH);
    assert!(!w.loaded(stale, Document::from("no")));
    assert!(w.loaded(load, Document::default()));
    w.load_pinned(scene, Document::from("no"));
    assert!(w.draft(scene).is_none());
    w.finish_save(saving.revision, Ok(()));
    assert_eq!(w.snapshot_count(scene), 0);
    assert_eq!(w.snapshot_count(Id::TRASH), 2);
    assert_eq!(w.purge_counts(Id::TRASH), PurgeCounts::default());
    let next = w.begin_save().unwrap();
    assert_eq!(next.removed, [scene, other, part]);
    assert_eq!(next.captures.len(), 1);
    assert_eq!(next.captures[0].item, kept);
    assert_eq!(next.bodies.len(), 1);
    assert_eq!(next.bodies[0].0, kept);
    w.finish_save(next.revision, Err(Failure::Disconnected));
    let retry = w.begin_save().unwrap();
    assert_eq!(retry.removed, next.removed);
    w.finish_save(retry.revision, Ok(()));
    assert_eq!(w.snapshot_count(kept), 1);
    assert!(!w.is_dirty());
}
