use lunita_application::{Edition, Failure, ImportOrigin, Library, Output, Workspace};
use lunita_domain::{Id, Kind, Location, Mark, Selection};
use lunita_storage::LocalLibrary;
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::Path,
};
use tempfile::TempDir;
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

fn library() -> (TempDir, LocalLibrary) {
    let dir = TempDir::new().unwrap();
    let p = dir.path();
    let lib = LocalLibrary::new(p.join("config"), p.join("data"), p.to_owned());
    (dir, lib)
}

fn contents(path: &Path) -> String {
    let mut zip = ZipArchive::new(File::open(path).unwrap()).unwrap();
    let mut all = String::new();
    for index in 0..zip.len() {
        let mut part = zip.by_index(index).unwrap();
        let name = part.name().unwrap().to_string();
        let mut xml = String::new();
        part.read_to_string(&mut xml).unwrap();
        if name == "mimetype" {
            assert_eq!(index, 0);
            assert_eq!(xml, "application/epub+zip");
            assert_eq!(part.compression(), CompressionMethod::Stored);
        } else if name.ends_with(".xhtml") {
            roxmltree::Document::parse(
                xml.trim_start_matches("<?xml version=\"1.0\" encoding=\"UTF-8\"?>")
                    .trim_start_matches("<!DOCTYPE html>"),
            )
            .unwrap();
        } else if !name.ends_with(".css") {
            roxmltree::Document::parse(&xml).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
        all.push_str(&xml);
    }
    all
}

#[test]
fn all_publishers_obey_the_preview_and_keep_working_titles_and_notes_private() {
    let (dir, lib) = library();
    let mut opened = lib
        .create(&dir.path().join("book.lun"), "Las olas & el sol")
        .unwrap();
    let mut w = Workspace::new(opened.project, opened.active, opened.body);
    w.rename(opened.active, "TITULO-PRIVADO").unwrap();
    w.metadata(opened.active, |d| d.notes = "NOTAS-PRIVADAS".into())
        .unwrap();
    w.edit(opened.active, |d| {
        d.insert("La víspera de la tormenta 🌙.", false)
    });
    w.comment(opened.active, 0..10, "COMENTARIO-PRIVADO")
        .unwrap();
    let section = w
        .add(Id::MANUSCRIPT, Kind::Folder, "Parte <segunda>")
        .unwrap();
    let other = w.add(section, Kind::Text, "TITULO-PRIVADO-2").unwrap();
    w.edit(other, |d| d.insert("El puerto se vació.", false));
    let ignore = w.add(section, Kind::Text, "EXCLUIR").unwrap();
    w.edit(ignore, |d| d.insert("EXCLUIR", false));
    w.metadata(ignore, |d| d.compile = false).unwrap();
    let trash = w.add(section, Kind::Text, "PAPELERA").unwrap();
    w.edit(trash, |d| d.insert("PAPELERA", false));
    w.relocate(trash, Location::end(Id::TRASH)).unwrap();
    let notes = w.add(Id::RESEARCH, Kind::Text, "INVESTIGACION").unwrap();
    w.edit(notes, |d| d.insert("INVESTIGACION", false));
    opened.repository.save(&w.pending()).unwrap();
    for format in [
        Output::Docx,
        Output::Epub,
        Output::Markdown,
        Output::Plain,
        Output::Html,
    ] {
        let path = dir.path().join(format!("book.{format:?}"));
        let mut edition = Edition::new(format);
        edition.author = "Inés & Luz".into();
        edition.scene_titles = false;
        opened.repository.publish(&path, &edition).unwrap();
        let all = if matches!(format, Output::Docx | Output::Epub) {
            contents(&path)
        } else {
            fs::read_to_string(&path).unwrap()
        };
        for private in [
            "TITULO-PRIVADO",
            "NOTAS-PRIVADAS",
            "COMENTARIO-PRIVADO",
            "EXCLUIR",
            "PAPELERA",
            "INVESTIGACION",
        ] {
            assert!(!all.contains(private), "{format:?}: {private}");
        }
        for public in ["Inés", "La víspera", "🌙", "El puerto", "segunda"] {
            assert!(all.contains(public), "{format:?}: {public}");
        }
        assert!(matches!(
            opened.repository.publish(&path, &edition),
            Err(Failure::Exists)
        ));
    }
}

#[test]
fn word_round_trip_preserves_nested_sections_and_inline_style() {
    let (dir, lib) = library();
    let mut opened = lib
        .create(&dir.path().join("book.lun"), "Luz & sombra")
        .unwrap();
    let mut w = Workspace::new(opened.project, opened.active, opened.body);
    let part = w.add(Id::MANUSCRIPT, Kind::Folder, "Primavera").unwrap();
    let inner = w.add(part, Kind::Folder, "El mar").unwrap();
    let a = w.add(inner, Kind::Text, "Mañana").unwrap();
    let text = "🌙 Noche\t& <luz>.\n\n  ¿Llegó?  \n";
    w.edit(a, |d| {
        d.insert(text, false);
        d.select(Selection { anchor: 2, head: 7 });
        for mark in [
            Mark::Bold,
            Mark::Italic,
            Mark::Strike,
            Mark::Underline,
            Mark::Highlight,
        ] {
            d.toggle(mark);
        }
    });
    opened.repository.save(&w.pending()).unwrap();
    let path = dir.path().join("intercambio.docx");
    let mut edition = Edition::new(Output::Docx);
    edition.author = "Inés Ruiz".into();
    opened.repository.publish(&path, &edition).unwrap();
    let imported = lib.import(&path, &dir.path().join("vuelta.lun")).unwrap();
    let p = &imported.project;
    assert_eq!(p.title(), "Luz & sombra");
    assert_eq!(p.node(Id::MANUSCRIPT).unwrap().details.notes, "Inés Ruiz");
    let find = |title: &str| p.nodes().find(|n| n.title == title).unwrap();
    let scene = find("Mañana");
    assert_eq!(scene.parent, Some(find("El mar").id));
    assert_eq!(find("El mar").parent, Some(find("Primavera").id));
    let body = imported.repository.load(scene.id).unwrap();
    assert_eq!(body.text(), text);
    assert_eq!(body.style_at(3).bits(), 31);
    assert_eq!(body.style_at(7).bits(), 0);
    assert_eq!(imported.import_report.unwrap().origin, ImportOrigin::Docx);
}

fn word(path: &Path, body: &str) {
    let mut zip = ZipWriter::new(File::create(path).unwrap());
    let ns = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    zip.start_file("word/styles.xml", SimpleFileOptions::default())
        .unwrap();
    write!(
        zip,
        r#"<w:styles xmlns:w="{ns}">
      <w:style w:styleId="Parte"><w:pPr><w:outlineLvl w:val="0"/></w:pPr></w:style>
      <w:style w:styleId="Cap"><w:name w:val="Título 2"/></w:style>
      <w:style w:styleId="Strong"><w:rPr><w:b/></w:rPr></w:style>
      <w:style w:styleId="Fuerte"><w:basedOn w:val="Strong"/><w:rPr><w:i/></w:rPr></w:style>
    </w:styles>"#
    )
    .unwrap();
    zip.start_file("word/document.xml", SimpleFileOptions::default())
        .unwrap();
    write!(
        zip,
        r#"<w:document xmlns:w="{ns}"><w:body>{body}</w:body></w:document>"#
    )
    .unwrap();
    zip.finish().unwrap();
}

#[test]
fn import_keeps_final_text_and_inherited_styles_without_following_links() {
    let (dir, lib) = library();
    let path = dir.path().join("Una noche.DOCX");
    word(
        &path,
        r#"
    <w:p><w:pPr><w:pStyle w:val="Parte"/></w:pPr><w:r><w:t>Invierno</w:t></w:r></w:p>
    <w:p><w:pPr><w:pStyle w:val="Cap"/></w:pPr><w:r><w:t>El lago</w:t></w:r></w:p>
    <w:p>
    <w:r><w:rPr><w:rStyle w:val="Fuerte"/></w:rPr><w:t>Él </w:t></w:r>
    <w:del><w:r><w:delText>nunca </w:delText></w:r></w:del>
    <w:ins><w:r><w:rPr><w:rStyle w:val="Fuerte"/><w:b w:val="0"/></w:rPr><w:t>volvió</w:t></w:r></w:ins>
    <w:r><w:br/><w:instrText>HYPERLINK "https://example.invalid"</w:instrText></w:r>
    <w:hyperlink><w:r><w:t>al lago.</w:t></w:r></w:hyperlink>
    <w:r><w:drawing/></w:r></w:p>
    <w:tbl><w:tr><w:tc><w:p><w:r><w:t>Fin.</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
    "#,
    );
    let before = fs::read(&path).unwrap();
    let copy = dir.path().join("nueva.lun");
    let book = lib.import(&path, &copy).unwrap();
    assert_eq!(book.project.title(), "Una noche");
    assert_eq!(book.project.node(book.active).unwrap().title, "El lago");
    assert_eq!(book.body.text(), "Él volvió\nal lago.\nFin.");
    assert!(book.body.style_at(1).has(Mark::Bold));
    assert!(!book.body.style_at(4).has(Mark::Bold));
    assert!(book.body.style_at(4).has(Mark::Italic));
    assert_eq!(book.import_report.unwrap().external_resources, 1);
    assert_eq!(fs::read(&path).unwrap(), before);
    assert!(matches!(lib.import(&path, &copy), Err(Failure::Exists)));
}

#[test]
fn invalid_docx_never_creates_a_partial_project() {
    let (dir, lib) = library();
    let path = dir.path().join("malo.docx");
    let dest = dir.path().join("nuevo.lun");
    for body in ["<w:p>", "<w:p/>", "<w:r><w:drawing/></w:r>"] {
        word(&path, body);
        assert!(lib.import(&path, &dest).is_err());
        assert!(!dest.exists());
    }
    fs::write(&path, "archivo truncado").unwrap();
    assert!(lib.import(&path, &dest).is_err());
    assert!(!dest.exists());
}

#[test]
fn portable_design_survives_copy_and_drives_both_books_and_the_thumbnail() {
    use lunita_application::{Paper, RunningText};
    let (dir, lib) = library();
    let path = |name: &str| dir.path().join(name);
    let input = path("portada.png");
    image::RgbaImage::from_pixel(48, 72, image::Rgba([56, 22, 107, 255]))
        .save(&input)
        .unwrap();
    let mut opened = lib
        .create(&path("cuento.lun"), "La víspera & el alba")
        .unwrap();
    let mut design = opened.design;
    design.cover = Some(lib.load_cover(&input).unwrap());
    fs::remove_file(input).unwrap();
    design.pages.paper = Paper::Trade;
    design.pages.points = 14;
    design.pages.css = "h2 {color: #994422;} p {text-align: left;}".into();
    design.pages.introduction = "<p>Para <strong>Inés</strong> &amp; <em>Mar</em>.</p>".into();
    design.pages.header = RunningText::Section;
    opened.repository.save_design(&design).unwrap();
    let mut w = Workspace::new(opened.project, opened.active, opened.body);
    w.rename(opened.active, "SECRETO").unwrap();
    w.metadata(opened.active, |d| d.notes = "NOTASPRIVADAS".into())
        .unwrap();
    w.edit(opened.active, |d| {
        d.insert(&("Vuelve la luz.\n".repeat(112) + "Fin del relato."), false)
    });
    opened
        .repository
        .copy(&path("copia.lun"), &w.pending())
        .unwrap();
    let mut copy = lib.open(&path("copia.lun")).unwrap();
    assert_eq!(copy.design, design);
    lunita_storage::thumbnail(&copy.path, &path("vista.png"), 36).unwrap();
    assert_eq!(
        image::image_dimensions(path("vista.png")).unwrap(),
        (24, 36)
    );
    let mut ed = Edition::new(Output::Epub);
    ed.scene_titles = false;
    ed.author = "Nerea".into();
    copy.repository.publish(&path("cuento.epub"), &ed).unwrap();
    let mut zip = ZipArchive::new(File::open(path("cuento.epub")).unwrap()).unwrap();
    let mut jpg = Vec::new();
    zip.by_name("EPUB/cover.jpg")
        .unwrap()
        .read_to_end(&mut jpg)
        .unwrap();
    assert_eq!(jpg, design.cover.as_deref().unwrap());
    let mut opf = String::new();
    zip.by_name("EPUB/book.opf")
        .unwrap()
        .read_to_string(&mut opf)
        .unwrap();
    assert!(opf.contains(r#"properties="cover-image""#));
    assert!(opf.contains(r#"<spine><itemref idref="cover"/>"#));
    let mut cover = String::new();
    zip.by_name("EPUB/cover.xhtml")
        .unwrap()
        .read_to_string(&mut cover)
        .unwrap();
    assert!(cover.contains(r#"src="cover.jpg""#));
    assert!(!cover.contains("SECRETO"));
    ed.format = Output::Pdf;
    let pdf = path("cuento.pdf");
    copy.repository.publish(&pdf, &ed).unwrap();
    assert!(matches!(
        copy.repository.publish(&pdf, &ed),
        Err(Failure::Exists)
    ));
    let bytes = fs::read(&pdf).unwrap();
    assert!(bytes.starts_with(b"%PDF-"));
    assert!(bytes.windows(5).any(|s| s == b"%%EOF"));
    // Poppler runs on CI. Keep the core test usable on bare development systems.
    if let Ok(text) = std::process::Command::new("pdftotext")
        .arg(&pdf)
        .arg("-")
        .output()
    {
        assert!(text.status.success());
        let raw = String::from_utf8(text.stdout).unwrap();
        let pages = raw.split_terminator('\x0c').collect::<Vec<_>>();
        assert!(pages.len() > 3);
        assert!(pages[0].trim().is_empty());
        assert!(pages[1].contains("La víspera & el alba"));
        assert!(pages[1].contains("Para Inés & Mar."));
        assert!(pages[1].trim_end().ends_with('1'));
        assert!(pages[2].trim_end().ends_with('2'));
        assert!(raw.contains("Fin del relato."));
        assert_eq!(raw.matches("Vuelve la luz.").count(), 112);
        assert!(!raw.contains("SECRETO") && !raw.contains("NOTASPRIVADAS"));
    }
    design.cover = None;
    copy.repository.save_design(&design).unwrap();
    assert!(lunita_storage::thumbnail(&copy.path, &path("removed.png"), 36).is_err());
    drop(copy);
    assert_eq!(lib.open(&path("copia.lun")).unwrap().design, design);
}

#[test]
fn invalid_covers_and_active_markup_cannot_replace_a_good_design() {
    let (dir, lib) = library();
    let path = dir.path().join("cuento.lun");
    let mut opened = lib.create(&path, "Historias").unwrap();
    assert!(lib.load_cover(&path).is_err());
    let mut good = opened.design.clone();
    good.pages.margin_mm = 25;
    opened.repository.save_design(&good).unwrap();
    let mut bad = good.clone();
    bad.pages.introduction = r#"<p><img src="file:///etc/passwd"/></p>"#.into();
    assert!(opened.repository.save_design(&bad).is_err());
    bad.pages.introduction = "<script>contenido</script>".into();
    assert!(opened.repository.save_design(&bad).is_err());
    bad.pages.introduction.clear();
    bad.pages.css = "p {background:url(https://example.org)}".into();
    assert!(opened.repository.save_design(&bad).is_err());
    bad.pages.css.clear();
    bad.cover = Some(vec![0, 1, 2].into());
    assert!(opened.repository.save_design(&bad).is_err());
    drop(opened);
    assert_eq!(lib.open(&path).unwrap().design, good);
}

#[test]
fn pictures_are_portable_shared_by_snapshots_and_exported_only_in_public_sections() {
    let (dir, lib) = library();
    let path = |name: &str| dir.path().join(name);
    let input = path("nombre-privado.png");
    let make = |color| {
        image::RgbaImage::from_pixel(240, 160, image::Rgba([color, 36, 72, 110]))
            .save(&input)
            .unwrap();
        lib.load_picture(&input).unwrap()
    };
    let picture = make(100);
    let secret = make(200);
    fs::remove_file(input).unwrap();
    let mut opened = lib.create(&path("original.lun"), "Mi libro").unwrap();
    let id = opened.active;
    let mut w = Workspace::new(opened.project, id, opened.body);
    w.edit(id, |d| {
        d.insert("Mar 🌙", false);
        d.insert_picture(picture.clone());
        d.insert_picture(picture.clone());
        d.insert("Fin", false);
    });
    let mut layout = picture.layout.with_width(Some(50));
    layout.alignment = lunita_domain::PictureAlignment::Right;
    w.edit(id, |d| {
        d.select(Selection { anchor: 6, head: 7 });
        d.format_picture(layout);
    });
    w.snapshot(id, "Dibujo").unwrap();
    let private = w.add(Id::RESEARCH, Kind::Text, "Notas").unwrap();
    w.edit(private, |d| d.insert_picture(secret));
    let batch = w.begin_save().unwrap();
    opened.repository.copy(&path("copia.lun"), &batch).unwrap();
    opened.repository.save(&batch).unwrap();
    w.finish_save(batch.revision, Ok(()));
    let copy = lib.open(&path("copia.lun")).unwrap();
    let doc = copy.repository.load(id).unwrap();
    assert_eq!(doc.pictures()[&6].key(), picture.key());
    assert_eq!(doc.pictures()[&6].layout, layout);
    assert_eq!(doc.pictures()[&8], picture);
    assert_eq!(doc.words(), 2);
    let db = rusqlite::Connection::open(path("original.lun")).unwrap();
    let count = || {
        db.query_row("SELECT count(*) FROM pictures", [], |r| r.get::<_, u32>(0))
            .unwrap()
    };
    assert_eq!(count(), 2);
    assert_eq!(
        db.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))
            .unwrap(),
        2
    );
    for format in [
        Output::Plain,
        Output::Markdown,
        Output::Html,
        Output::Epub,
        Output::Docx,
        Output::Pdf,
    ] {
        let target = path(&format!("export.{format:?}"));
        copy.repository
            .publish(&target, &Edition::new(format))
            .unwrap();
        match format {
            Output::Epub | Output::Docx => {
                let mut archive = ZipArchive::new(File::open(target).unwrap()).unwrap();
                let mut all = String::new();
                let mut images = 0;
                for i in 0..archive.len() {
                    let mut file = archive.by_index(i).unwrap();
                    if file.name().unwrap().ends_with(".png") {
                        images += 1;
                        let mut data = vec![];
                        file.read_to_end(&mut data).unwrap();
                        assert_eq!(data, picture.bytes());
                    } else if file.name().unwrap() != "mimetype"
                        && !file.name().unwrap().ends_with(".css")
                    {
                        let mut xml = String::new();
                        file.read_to_string(&mut xml).unwrap();
                        roxmltree::Document::parse(
                            xml.trim_start_matches("<?xml version=\"1.0\" encoding=\"UTF-8\"?>")
                                .trim_start_matches("<!DOCTYPE html>"),
                        )
                        .unwrap();
                        all.push_str(&xml);
                    }
                }
                assert_eq!(images, 1);
                assert!(all.contains("figure1.png"));
                if format == Output::Docx {
                    assert!(all.contains(r#"<w:jc w:val="right"/>"#));
                    assert!(all.contains(r#"<wp:extent cx="2865755" cy="1910503"/>"#));
                } else {
                    assert!(all.contains("width:50%;max-width:100%;height:auto;margin:0 0 0 auto"));
                }
                assert_eq!(
                    all.matches(if format == Output::Epub {
                        "<img "
                    } else {
                        "<w:drawing>"
                    })
                    .count(),
                    2
                );
                assert!(!all.contains("nombre-privado"));
            }
            Output::Pdf => assert!(
                String::from_utf8_lossy(&fs::read(target).unwrap()).contains("/Subtype /Image")
            ),
            _ => {
                let text = fs::read_to_string(target).unwrap();
                assert!(!text.contains(lunita_domain::OBJECT));
                if format != Output::Plain {
                    assert!(
                        text.contains("width:50%;max-width:100%;height:auto;margin:0 0 0 auto")
                    );
                }
                assert_eq!(
                    text.matches(if format == Output::Plain {
                        "[Imagen]"
                    } else {
                        "data:image/png;base64,"
                    })
                    .count(),
                    2
                );
            }
        }
    }
    for owner in [id, private] {
        w.edit(owner, |d| {
            d.select(Selection {
                anchor: 0,
                head: d.body().len(),
            });
            d.insert("Texto", false);
        });
    }
    opened.repository.save(&w.pending()).unwrap();
    assert_eq!(count(), 1);
    drop(opened.repository);
    let reopened = lib.open(&path("original.lun")).unwrap();
    assert!(reopened.repository.load(id).unwrap().pictures().is_empty());
    let version = reopened.repository.versions(id).unwrap()[0].id;
    let restored = reopened.repository.version(id, version).unwrap();
    assert_eq!(restored.pictures(), doc.pictures());
}
