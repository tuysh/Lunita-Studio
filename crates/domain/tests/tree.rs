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

#[test]
fn section_targets_roll_up_once_and_folders_can_contain_prose() {
    use lunita_domain::SectionTotals;
    let mut p = Project::new("Mareas").unwrap();
    let part = p.add(Id::MANUSCRIPT, Kind::Folder, "I").unwrap();
    let chapter = p.add(part, Kind::Folder, "En el faro").unwrap();
    let a = p.add(chapter, Kind::Text, "La señal").unwrap();
    let b = p.add(part, Kind::Text, "La luz").unwrap();
    p.update_counts(chapter, 3, 10).unwrap();
    p.update_counts(a, 210, 970).unwrap();
    p.update_counts(b, 370, 1900).unwrap();
    p.details_mut(a).unwrap().goal = 300;
    p.details_mut(b).unwrap().goal = 400;
    let sections = p.section_totals();
    assert_eq!(
        sections[&part],
        SectionTotals {
            words: 583,
            goal: 700,
            scenes: 2,
            covered_scenes: 2,
            covered_words: 580,
        }
    );
    assert!(sections[&part].is_partial()); // the chapter's own 3 words have no target
    assert_eq!(sections[&chapter].words, 213);
    assert!(!sections.contains_key(&a));
    p.details_mut(chapter).unwrap().goal = 550;
    let section = p.section_totals()[&part];
    assert_eq!(section.goal, 950);
    assert_eq!(section.covered_words, 583);
    assert!(!section.is_partial());
    p.set_goal(2400);
    assert_eq!(p.section_totals()[&Id::MANUSCRIPT].goal, 2400);
    p.relocate(chapter, Location::end(Id::RESEARCH)).unwrap();
    let sections = p.section_totals();
    assert_eq!(sections[&part].words, 370);
    assert_eq!(sections[&Id::RESEARCH].words, 213);
    assert_eq!(sections[&Id::TRASH], SectionTotals::default());
}

#[test]
fn partial_targets_include_only_the_scenes_they_cover() {
    let mut p = Project::new("Mareas").unwrap();
    let part = p.add(Id::MANUSCRIPT, Kind::Folder, "I").unwrap();
    let a = p.add(part, Kind::Text, "El faro").unwrap();
    let b = p.add(part, Kind::Text, "La carta").unwrap();
    p.update_counts(a, 246, 1396).unwrap();
    assert!(!p.section_totals()[&part].is_partial());
    p.details_mut(a).unwrap().goal = 450;
    // An empty scene still matters when reporting coverage.
    assert!(p.section_totals()[&part].is_partial());
    p.update_counts(b, 337, 1900).unwrap();
    let section = p.section_totals()[&part];
    assert!(section.is_partial());
    assert_eq!(
        (section.words, section.covered_words, section.goal),
        (583, 246, 450)
    );
    assert_eq!((section.covered_scenes, section.scenes), (1, 2));
    p.details_mut(part).unwrap().goal = 800;
    let section = p.section_totals()[&part];
    assert!(!section.is_partial());
    assert_eq!((section.covered_words, section.goal), (583, 800));
    assert_eq!(section.covered_scenes, 2);
    p.details_mut(part).unwrap().goal = 0;
    p.relocate(b, Location::end(Id::RESEARCH)).unwrap();
    assert!(!p.section_totals()[&part].is_partial());
    assert_eq!(p.section_totals()[&Id::RESEARCH].covered_words, 0);
}

#[test]
fn emptying_is_recursive_preserves_the_roots_and_never_reuses_ids() {
    let mut p = Project::new("Bruma").unwrap();
    let keep = p.add(Id::MANUSCRIPT, Kind::Text, "Conservar").unwrap();
    let part = p.add(Id::RESEARCH, Kind::Folder, "Notas").unwrap();
    let sub = p.add(part, Kind::Folder, "Viajes").unwrap();
    let rescued = p.add(sub, Kind::Text, "Billetes").unwrap();
    let diary = p.add(sub, Kind::Text, "Diario").unwrap();
    let second = p.add(Id::MANUSCRIPT, Kind::Text, "Anexo").unwrap();
    p.update_counts(keep, 5, 20).unwrap();
    p.update_counts(Id::TRASH, 2, 8).unwrap();
    p.relocate(part, Location::end(Id::TRASH)).unwrap();
    p.relocate(second, Location::end(Id::TRASH)).unwrap();
    assert!(p.in_trash(rescued));
    assert_eq!(p.restore_location(rescued).unwrap().parent, Id::RESEARCH);
    p.restore(rescued).unwrap();
    assert_eq!(p.empty_trash(), [part, sub, diary, second]);
    assert!(p.empty_trash().is_empty());
    assert_eq!(p.subtree(Id::TRASH), [Id::TRASH]);
    assert_eq!(p.node(Id::TRASH).unwrap().words, 2);
    assert_eq!(p.subtree(Id::RESEARCH), [Id::RESEARCH, rescued]);
    assert_eq!(p.subtree(Id::MANUSCRIPT), [Id::MANUSCRIPT, keep]);
    assert_eq!(p.words(), 5);
    assert!(p.add(Id::MANUSCRIPT, Kind::Text, "Después").unwrap() > second);
}
