use lunita_domain::{Id, Kind, Location, Project, TreeError};

#[test]
fn the_three_views_use_one_order_and_stable_ids() {
    let mut p = Project::new("Bruma").unwrap();
    let folder = p.add(Id::MANUSCRIPT, Kind::Folder, "Parte 1").unwrap();
    let first = p.add(folder, Kind::Text, "A").unwrap();
    let last = p.add(folder, Kind::Text, "B").unwrap();
    p.update_counts(first, 10, 70).unwrap();
    p.update_counts(folder, 4, 20).unwrap();
    let old = p
        .relocate(
            last,
            Location {
                parent: folder,
                index: 0,
            },
        )
        .unwrap();
    assert_eq!(
        p.subtree(Id::MANUSCRIPT),
        [Id::MANUSCRIPT, folder, last, first]
    );
    assert_eq!(p.rows(Id::MANUSCRIPT, |id| id != folder).len(), 2);
    p.relocate(last, old).unwrap();
    assert_eq!(p.subtree(folder), [folder, first, last]);
    assert_eq!(p.words(), 14);
    p.relocate(folder, Location::end(Id::TRASH)).unwrap();
    assert_eq!(p.words(), 0);
    assert_eq!(p.root(first), Some(Id::TRASH));
    p.restore(folder).unwrap();
    assert_eq!(p.words(), 14);
    assert_eq!(p.ancestors(first), [folder, Id::MANUSCRIPT]);
}

#[test]
fn invalid_edits_never_detach_a_node() {
    let mut p = Project::new("Bruma").unwrap();
    let folder = p.add(Id::MANUSCRIPT, Kind::Folder, "I").unwrap();
    let sub = p.add(folder, Kind::Folder, "II").unwrap();
    let text = p.add(sub, Kind::Text, "III").unwrap();
    assert_eq!(
        p.relocate(folder, Location::end(sub)),
        Err(TreeError::Cycle)
    );
    assert_eq!(
        p.relocate(folder, Location::end(text)),
        Err(TreeError::NotFolder)
    );
    assert_eq!(p.purge(sub), Err(TreeError::NotInTrash));
    assert_eq!(p.rename(Id::RESEARCH, "Cambio"), Err(TreeError::Root));
    assert_eq!(p.purge(Id::TRASH), Err(TreeError::Root));
    assert_eq!(
        p.subtree(Id::MANUSCRIPT),
        [Id::MANUSCRIPT, folder, sub, text]
    );
}

#[test]
fn restored_scene_survives_the_loss_of_its_former_folder() {
    let mut p = Project::new("Bruma").unwrap();
    let folder = p.add(Id::RESEARCH, Kind::Folder, "Notas").unwrap();
    let text = p.add(folder, Kind::Text, "Diario").unwrap();
    p.relocate(text, Location::end(Id::TRASH)).unwrap();
    p.relocate(folder, Location::end(Id::TRASH)).unwrap();
    p.purge(folder).unwrap();
    p.restore(text).unwrap();
    assert_eq!(p.root(text), Some(Id::MANUSCRIPT));
    assert!(p.add(Id::RESEARCH, Kind::Text, "Notas").unwrap().get() > text.get());
}

#[test]
fn invalid_tree_from_disk_is_refused() {
    let mut p = Project::new("Bruma").unwrap();
    let scene = p.add(Id::MANUSCRIPT, Kind::Text, "Puerto").unwrap();
    let mut rows = p.nodes().cloned().collect::<Vec<_>>();
    rows[0].children.push(scene);
    assert!(Project::rebuild("Bruma", 0, p.next_id(), rows).is_err());
}

#[test]
fn reading_order_includes_folder_text_and_stops_at_project_sections() {
    let mut p = Project::new("Bruma").unwrap();
    let first = p.add(Id::MANUSCRIPT, Kind::Text, "Prólogo").unwrap();
    let part = p.add(Id::MANUSCRIPT, Kind::Folder, "I").unwrap();
    let chapter = p.add(part, Kind::Folder, "Capítulo").unwrap();
    let scene = p.add(chapter, Kind::Text, "Costa").unwrap();
    let note = p.add(Id::RESEARCH, Kind::Text, "Apuntes").unwrap();
    let last = p.add(Id::MANUSCRIPT, Kind::Text, "Epílogo").unwrap();
    assert_eq!(p.text_neighbors(first, true).next(), Some(scene));
    p.update_counts(part, 1, 3).unwrap();
    assert_eq!(
        p.text_neighbors(first, true).collect::<Vec<_>>(),
        [part, scene, last]
    );
    assert_eq!(
        p.text_neighbors(last, false).collect::<Vec<_>>(),
        [scene, part, first]
    );
    assert_eq!(p.text_neighbors(note, false).next(), None);
    assert_eq!(p.text_neighbors(last, true).next(), None);
    p.relocate(part, Location::end(Id::TRASH)).unwrap();
    assert_eq!(p.text_neighbors(first, true).next(), Some(last));
    assert_eq!(p.text_neighbors(part, true).next(), Some(scene));
}
