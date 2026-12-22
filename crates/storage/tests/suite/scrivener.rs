//! Synthetic, tiny projects built here. These are deliberately not vendor fixtures.
use lunita_application::{Failure, Library};
use lunita_domain::{Id, Mark, Status};
use lunita_storage::LocalLibrary;
use std::{fs, path::PathBuf};

struct Book {
    _temp: tempfile::TempDir,
    source: PathBuf,
    target: PathBuf,
    library: LocalLibrary,
}

const KEY: &str = "0a87fbde-11aa-4e17-8a31-c79a321fad00";
const BASIC: &str = r#"<ScrivenerProject Version="2.0">
<Binder><BinderItem Type="DraftFolder" UUID="00000000-0000-4000-9000-000000000001">
<Children>
  <BinderItem Type="Folder" UUID="00000000-0000-4000-9000-000000000002">
    <Title>Parte I</Title>
    <Children>
      <BinderItem Type="Text" UUID="0A87FBDE-11AA-4E17-8A31-C79A321FAD00">
        <Title>Frío &amp; bruma</Title>
        <MetaData><IncludeInCompile>NO</IncludeInCompile><StatusID>2</StatusID><LabelID>3</LabelID></MetaData>
        <TextSettings><Target Type="Words">275</Target></TextSettings>
      </BinderItem>
      <BinderItem Type="Text" UUID="00000000-0000-4000-9000-000000000003"><Title>Final</Title></BinderItem>
    </Children>
  </BinderItem>
</Children></BinderItem>
<BinderItem Type="ResearchFolder" UUID="00000000-0000-4000-9000-000000000004">
<Children><BinderItem Type="PDF" UUID="00000000-0000-4000-9000-000000000005"><Title>Almanaque</Title></BinderItem></Children>
</BinderItem></Binder>
<ProjectTargets><DraftTarget Type="Words">10000</DraftTarget></ProjectTargets>
<LabelSettings><Labels><Label ID="3">Ada</Label></Labels></LabelSettings>
<StatusSettings><StatusItems><Status ID="2">Revisión</Status></StatusItems></StatusSettings>
</ScrivenerProject>"#;
const LEGACY: &str = r#"<ScrivenerProject Version="1.0"><Binder>
<BinderItem Type="DraftFolder" ID="0">
  <Children><BinderItem Type="Text" ID="4"><Title>Amanecer</Title></BinderItem></Children>
</BinderItem><BinderItem Type="TrashFolder" ID="5">
  <Children><BinderItem Type="Text" ID="6"><Title>Recorte</Title></BinderItem></Children>
</BinderItem></Binder></ScrivenerProject>"#;

fn book(manifest: &str) -> Book {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let source = dir.join("Mar.scriv");
    let target = dir.join("Nuevo.lun");
    let library = LocalLibrary::new(dir.join("config"), dir.join("data"), dir.to_path_buf());
    fs::create_dir_all(source.join("Files/Data").join(KEY)).unwrap();
    fs::create_dir_all(source.join("Files/Docs")).unwrap();
    fs::write(source.join("Mar.scrivx"), manifest).unwrap();
    Book {
        _temp: temp,
        source,
        target,
        library,
    }
}

#[test]
fn preserves_order_notes_style_and_goals_in_separate_file() {
    let b = book(BASIC);
    let page = b.source.join("Files/Data").join(KEY);
    let rtf = br"{\rtf1\ansi Primera {\i tarde}.\par}";
    fs::write(page.join("content.rtf"), rtf).unwrap();
    fs::write(page.join("synopsis.txt"), "La tormenta.\n").unwrap();
    fs::write(page.join("notes.rtf"), br"{\rtf1 Secreto.}").unwrap();
    let project = b.library.import(&b.source, &b.target).unwrap();
    let report = project.import_report.unwrap();
    assert_eq!(report.nonempty, 1);
    assert_eq!(report.empty, 1);
    assert_eq!(report.external_resources, 1);
    assert_eq!(project.project.title(), "Mar");
    assert_eq!(project.project.goal(), 10_000);
    assert_eq!(project.project.words(), 2);
    assert_eq!(project.body.text(), "Primera tarde.");
    assert!(project.body.style_at(9).has(Mark::Italic));
    let p = &project.project;
    let order = p.subtree(Id::MANUSCRIPT);
    assert_eq!(order.len(), 4);
    assert_eq!(order[2], project.active);
    assert_eq!(p.node(order[1]).unwrap().title, "Parte I");
    assert_eq!(p.node(order[3]).unwrap().title, "Final");
    let scene = p.node(project.active).unwrap();
    assert_eq!(scene.title, "Frío & bruma");
    assert_eq!(scene.details.label, "Ada");
    assert_eq!(scene.details.status, Status::Review);
    assert_eq!(scene.details.goal, 275);
    assert!(!scene.details.compile);
    assert_eq!(scene.details.synopsis, "La tormenta.");
    assert_eq!(scene.details.notes, "Secreto.");
    let media = p.node(p.subtree(Id::RESEARCH)[1]).unwrap();
    assert!(!media.details.compile);
    assert!(media.details.notes.contains("Almanaque"));
    assert_eq!(fs::read(page.join("content.rtf")).unwrap(), rtf);
    assert_eq!(
        fs::read_to_string(b.source.join("Mar.scrivx")).unwrap(),
        BASIC
    );
    drop(project);
    assert!(b.library.open(&b.target).unwrap().import_report.is_none());
    assert!(matches!(
        b.library.import(&b.source, &b.target),
        Err(Failure::Exists)
    ));
}

#[test]
fn numeric_ids_keep_trash_separate_from_the_manuscript() {
    let b = book(LEGACY);
    let docs = b.source.join("Files/Docs");
    fs::write(docs.join("4.rtf"), br"{\rtf1 Luna.}").unwrap();
    fs::write(docs.join("4_synopsis.txt"), "Ada vuelve.").unwrap();
    fs::write(docs.join("6.rtf"), br"{\rtf1 Otra tarde.}").unwrap();
    let project = b
        .library
        .import(&b.source.join("Mar.scrivx"), &b.target)
        .unwrap();
    assert_eq!(project.body.text(), "Luna.");
    assert_eq!(project.project.words(), 1);
    assert_eq!(
        project
            .project
            .node(project.active)
            .unwrap()
            .details
            .synopsis,
        "Ada vuelve."
    );
    let trash = project.project.subtree(Id::TRASH);
    assert_eq!(
        project.repository.load(trash[1]).unwrap().text(),
        "Otra tarde."
    );
}

#[test]
fn unreadable_late_scene_rolls_back_everything() {
    let b = book(LEGACY);
    let docs = b.source.join("Files/Docs");
    fs::write(docs.join("4.rtf"), br"{\rtf1 Luna.}").unwrap();
    fs::write(docs.join("6.rtf"), br"{\rtf1 Truncated").unwrap();
    let err = b.library.import(&b.source, &b.target).err().unwrap();
    assert!(err.to_string().contains("Recorte"));
    assert!(!b.target.exists());
    assert_eq!(fs::read_dir(b.target.parent().unwrap()).unwrap().count(), 1);
}

#[test]
fn import_refuses_ambiguous_incomplete_or_unsafe_sources() {
    for xml in [
        LEGACY.replace("ID=\"4\"", "ID=\"../4\""),
        LEGACY.replace("ID=\"6\"", "ID=\"4\""),
        LEGACY.replace("1.0", "9.0"),
        LEGACY.replace("DraftFolder", "Folder"),
        format!("<!DOCTYPE ScrivenerProject>{LEGACY}"),
        BASIC.replace("0A87FBDE", "not-a-key"),
    ] {
        let b = book(&xml);
        assert!(b.library.import(&b.source, &b.target).is_err(), "{xml}");
        assert!(!b.target.exists());
    }
    let b = book(LEGACY);
    assert!(
        b.library
            .import(&b.source, &b.source.join("New.lun"))
            .is_err()
    );
    assert!(!b.source.join("New.lun").exists());
    fs::write(b.source.join("Otra.scrivx"), LEGACY).unwrap();
    assert!(b.library.import(&b.source, &b.target).is_err());
    assert!(!b.target.exists());
}

#[cfg(unix)]
#[test]
fn does_not_read_linked_content_or_linked_directories() {
    use std::os::unix::fs::symlink;
    let b = book(LEGACY);
    let external = b._temp.path().join("external.rtf");
    fs::write(&external, br"{\rtf1 Contents.}").unwrap();
    symlink(external, b.source.join("Files/Docs/4.rtf")).unwrap();
    assert!(b.library.import(&b.source, &b.target).is_err());
    assert!(!b.target.exists());
    let b = book(BASIC);
    let data = b.source.join("Files/Data");
    let page = data.join(KEY);
    let outside = b._temp.path().join("outside");
    fs::rename(&page, &outside).unwrap();
    symlink(outside, page).unwrap();
    assert!(b.library.import(&b.source, &b.target).is_err());
    assert!(!b.target.exists());
}
