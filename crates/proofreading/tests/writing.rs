use lunita_application::{Finding, Proofreader, SharedSpeller, Workspace};
use lunita_domain::{Document, Id, Kind, Project};
use lunita_proofreading::Spanish;
use std::sync::LazyLock;

static ES: LazyLock<SharedSpeller> = LazyLock::new(Spanish::shared);

fn story() -> Workspace {
    let mut p = Project::new("La costa").unwrap();
    let id = p.add(Id::MANUSCRIPT, Kind::Text, "Prólogo").unwrap();
    Workspace::new(p, id, Document::default())
}

fn words(reader: &Proofreader, doc: &Document) -> Vec<String> {
    reader
        .issues(doc, 0..doc.len())
        .into_iter()
        .map(|i| doc.slice(i.range))
        .collect()
}

#[test]
fn fiction_keeps_scalar_offsets_across_emoji_accents_and_spanish_dialogue() {
    let reader = story().proofreader(&ES);
    let doc = Document::from(
        "🌙 —¿I\u{301}ñigo? —dijo Vera—. «El arbol, el corazon y el cafe\u{301}».\n¡Vamos! Yo quería escrivir…",
    );
    assert_eq!(words(&reader, &doc), ["arbol", "corazon", "escrivir"]);
    for issue in reader.issues(&doc, 0..doc.len()) {
        assert_eq!(issue.finding, Finding::Spelling);
        assert_eq!(issue.range, issue.edit_range());
        assert!(!reader.suggestions(&doc.slice(issue.range)).is_empty());
    }
    let doc = Document::from(
        "¡Siéntate! Oí a Inés. Vos tenés razón. \n—Te quiero —susurró—. Contándoselo ahora, ¿no?",
    );
    assert!(words(&reader, &doc).is_empty());
}

#[test]
fn protected_tokens_and_numeric_codes_are_not_sent_to_the_dictionary() {
    let reader = story().proofreader(&ES);
    let doc = Document::from(
        "—Visita https://ejemplo.org/camion. pruebax@dominio.es www.inventadozz.com C3PO 3ABC NASA II #ArbolZ @Havia Xx_zx /tmp/pruebazz.lun 龙中文 Привет O’Neill.\nÁrbol, bolver.",
    );
    assert_eq!(words(&reader, &doc), ["bolver"]);
    for text in [
        "nombre@arbol",
        "https://faro.es/arbol",
        "C3PO",
        "un_arbol",
        "@arbol",
        ".arbol",
        "...",
        "arbol.cancion",
        "qEu",
        "arbol ",
    ] {
        let doc = Document::from(text);
        assert!(reader.automatic(&doc, doc.len()).is_none(), "{text}");
    }
}

#[test]
fn local_words_suppress_spelling_and_autocorrection_without_affecting_another_story() {
    let mut session = story();
    let old = session.proofreader(&ES);
    let doc = Document::from("—¡Arbol! Atherlyon ☀");
    assert_eq!(words(&old, &doc), ["Arbol", "Atherlyon"]);
    assert_eq!(old.automatic(&doc, 8), Some((2..7, "Árbol".to_string())));
    session.learn_word("Arbol").unwrap();
    session.ignore_word("Atherlyon").unwrap();
    let reader = session.proofreader(&ES);
    assert!(words(&reader, &doc).is_empty());
    assert_eq!(reader.automatic(&doc, 8), None);
    session.reset_ignored();
    assert_eq!(words(&session.proofreader(&ES), &doc), ["Atherlyon"]);
    assert_eq!(words(&old, &doc), ["Arbol", "Atherlyon"]);
    assert_eq!(
        words(&story().proofreader(&ES), &doc),
        ["Arbol", "Atherlyon"]
    );
}

#[test]
fn only_adjacent_words_with_horizontal_spaces_are_repeats() {
    let reader = story().proofreader(&ES);
    let doc =
        Document::from("No, no. El mar.\nEl mar mar, el  el cielo. Noche\nNoche. Luna —luna—.");
    let issues = reader.issues(&doc, 0..doc.len());
    assert_eq!(issues.len(), 2, "{issues:?}");
    assert_eq!(doc.slice(issues[0].edit_range()), " mar");
    assert_eq!(doc.slice(issues[1].edit_range()), "  el");
}

#[test]
fn next_and_previous_wrap_and_handle_repeats_urls_and_accents_at_block_edges() {
    let reader = story().proofreader(&ES);
    let source = format!(
        "{}cancion {}hola hola {}https://hola.es/abccddd {}a\u{301}rbol, cafe.",
        " ".repeat(8190),
        " ".repeat(8192 - 12),
        " ".repeat(8192 - 10),
        " ".repeat(8192 - 25)
    );
    let doc = Document::from(source.as_str());
    let all = reader.issues(&doc, 0..doc.len());
    assert_eq!(words(&reader, &doc), ["cancion", "hola", "cafe"]);
    for i in 0..all.len() {
        let issue = &all[i];
        for at in issue.range.start..=issue.range.end {
            assert_eq!(reader.at(&doc, at).as_ref(), Some(issue));
        }
        let next = &all[(i + 1) % all.len()];
        let prev = &all[(i + all.len() - 1) % all.len()];
        assert_eq!(
            reader.seek(&doc, issue.range.end, true, || false).as_ref(),
            Some(next)
        );
        assert_eq!(
            reader
                .seek(&doc, issue.range.start, false, || false)
                .as_ref(),
            Some(prev)
        );
        let one = reader.issues(&doc, issue.range.start..issue.range.start + 1);
        assert_eq!(one.as_slice(), std::slice::from_ref(issue));
    }
    assert!(reader.seek(&doc, 0, true, || true).is_none());
}

#[test]
fn very_long_tokens_do_not_turn_into_invented_words_at_the_viewport_edge() {
    let reader = story().proofreader(&ES);
    let source = format!("{} qeu", "zzw".repeat(35_000));
    let doc = Document::from(source.as_str());
    assert!(reader.issues(&doc, 60_000..61_000).is_empty());
    assert_eq!(words(&reader, &doc), ["qeu"]);
    assert!(reader.automatic(&doc, 60_000).is_none());
    assert_eq!(reader.automatic(&doc, doc.len()).unwrap().1, "que");
}

#[test]
fn the_names_of_the_story_are_suggestions_only_for_this_project() {
    let mut first = story();
    first.learn_word("Atherlyon").unwrap();
    first.ignore_word("Nirevelia").unwrap();
    let reader = first.proofreader(&ES);
    for typo in ["Atherlyno", "Atherlyonn", "Atherlion", "Aterlyon"] {
        let doc = Document::from(typo);
        assert_eq!(reader.suggestions(typo)[0], "Atherlyon");
        assert!(reader.automatic(&doc, doc.len()).is_none());
    }
    assert!(reader.suggestions("atherlyon").is_empty());
    assert!(
        !reader
            .suggestions("Nirevelya")
            .iter()
            .any(|s| s == "Nirevelia")
    );
    assert!(
        !story()
            .proofreader(&ES)
            .suggestions("Aterlyon")
            .iter()
            .any(|s| s == "Atherlyon")
    );
}

#[test]
fn a_single_omission_tracks_its_location_not_the_word_or_other_chapters() {
    let mut session = story();
    let id = session.selected();
    session.edit(id, |d| d.insert("El mar mar. El mar mar.", false));
    let before = session.draft(id).unwrap();
    let revision = before.revision();
    let doc = before.body().clone();
    let reader = session.proofreader(&ES);
    let first = reader.seek(&doc, 0, true, || false).unwrap();
    let serial = session.revision();
    assert!(session.ignore_once(id, revision, &first));
    assert!(!session.ignore_once(id, revision, &first));
    assert_eq!(session.revision(), serial);
    assert_eq!(session.ignored_count(), 1);
    assert_eq!(reader.issues(&doc, 0..doc.len()).len(), 2);
    let reduced = session.proofreader(&ES);
    let only = reduced.issues(&doc, 0..doc.len());
    assert_eq!(only.len(), 1);
    assert_eq!(only[0].range, 19..22);
    assert_eq!(
        reduced.seek(&doc, doc.len(), true, || false),
        Some(only[0].clone())
    );
    let second = session.add(Id::MANUSCRIPT, Kind::Text, "Otra").unwrap();
    assert_eq!(
        session
            .proofreader_for(second, &ES)
            .issues(&doc, 0..doc.len())
            .len(),
        2
    );
    session.edit(id, |d| {
        d.select(lunita_domain::Selection::caret(0));
        d.insert("Hola. ", false);
    });
    assert!(!session.ignore_once(id, revision, &first));
    assert_eq!(session.ignored_count(), 1);
    let updated = session.draft(id).unwrap().body();
    assert_eq!(
        session.proofreader(&ES).issues(updated, 0..updated.len())[0].range,
        25..28
    );
    session.edit(id, |d| {
        d.correct(9..12, "mar", "sol");
    });
    assert_eq!(session.ignored_count(), 0);
    session.edit(id, |d| d.undo());
    let updated = session.draft(id).unwrap().body();
    assert_eq!(
        session
            .proofreader(&ES)
            .issues(updated, 0..updated.len())
            .len(),
        2
    );
}

#[test]
fn sentence_case_accents_and_single_letter_words_do_not_hide_duplicates() {
    let text = Document::from(
        "El el sol. Iba a a casa. ¿Árbol árbol? Y y yo... No, no. Sí si. O u. Café cafe\u{301}. Cafe\u{301} café.",
    );
    assert_eq!(
        words(&story().proofreader(&ES), &text),
        ["el", "a", "árbol", "y", "cafe\u{301}", "café"]
    );
}

#[test]
fn manuscript_review_follows_folder_prose_and_unsaved_text_and_wraps_once() {
    use lunita_application::ReviewScope::{Manuscript, Scene};
    let mut book = story();
    let origin = book.selected();
    let mut add = |parent, kind, title, text: &str| {
        let id = book.add(parent, kind, title).unwrap();
        book.edit(id, |d| d.insert(text, false));
        id
    };
    let folder = add(Id::MANUSCRIPT, Kind::Folder, "Parte", "pajaro");
    let middle = add(folder, Kind::Text, "Viaje", "arbol y escrivir.");
    add(folder, Kind::Folder, "Intermedio", "");
    let last = add(Id::MANUSCRIPT, Kind::Text, "Final", "corazon");
    let research = add(Id::RESEARCH, Kind::Text, "Nota", "arvol");
    let trash = add(Id::MANUSCRIPT, Kind::Text, "Eliminada", "qeu");
    book.relocate(trash, lunita_domain::Location::end(Id::TRASH))
        .unwrap();
    book.edit(origin, |d| d.insert("cancion", false));
    book.select(middle).unwrap();
    let inspect = |scope, forward| {
        book.review_route(scope, 7, forward, false)
            .into_iter()
            .map(|section| {
                let body = book.draft(section.id).unwrap().body();
                let reader = book.proofreader_for(section.id, &ES);
                assert!(section.find(&reader, body, || true).is_none());
                let issue = section.find(&reader, body, || false).unwrap();
                (section.id, body.slice(issue.range), section.wrapped)
            })
            .collect::<Vec<_>>()
    };
    let forward = inspect(Manuscript, true);
    assert_eq!(
        forward,
        vec![
            (middle, "escrivir".into(), false),
            (last, "corazon".into(), false),
            (origin, "cancion".into(), true),
            (folder, "pajaro".into(), true),
            (middle, "arbol".into(), true)
        ]
    );
    let backward = inspect(Manuscript, false);
    assert_eq!(
        backward,
        vec![
            (middle, "arbol".into(), false),
            (folder, "pajaro".into(), false),
            (origin, "cancion".into(), false),
            (last, "corazon".into(), true),
            (middle, "escrivir".into(), true)
        ]
    );
    assert_eq!(inspect(Scene, true).len(), 2);
    book.select(research).unwrap();
    assert!(
        book.review_route(Manuscript, 0, true, true)
            .iter()
            .all(|s| s.id == research)
    );
    book.select(trash).unwrap();
    assert!(book.review_route(Manuscript, 0, true, true).is_empty());
}
