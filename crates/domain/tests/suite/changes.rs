use lunita_domain::{Document, Mark, PassageChange};

/// Every unmarked run must stay identical. Painting a change never rewrites
/// either document, and applying all highlighted passages yields the other.
fn changes(current: &str, old: &str) -> Vec<(String, String)> {
    let current = Document::from(current);
    let old = Document::from(old);
    let diff = current.changes_since(&old);
    let mut cursor = (0, 0);
    let mut result = Vec::new();
    for PassageChange {
        current: a,
        snapshot: b,
    } in diff.passages
    {
        assert_eq!(
            current.slice(cursor.0..a.start),
            old.slice(cursor.1..b.start),
            "{:?} vs {:?} at {a:?} {b:?} after {result:?}",
            current.text(),
            old.text()
        );
        assert_ne!(current.slice(a.clone()), old.slice(b.clone()));
        cursor = (a.end, b.end);
        result.push((current.slice(a), old.slice(b)));
    }
    assert_eq!(
        current.slice(cursor.0..current.len()),
        old.slice(cursor.1..old.len())
    );
    result
}

#[test]
fn inserted_opening_marks_only_the_ten_new_words_and_their_space() {
    let addition = "Vera recordaría siempre el olor a sal de aquella noche. ";
    let previous = "La primera vez que el faro se encendió.";
    let current = format!("{addition}{previous}");
    assert_eq!(changes(&current, previous), [(addition.into(), "".into())]);
    assert_eq!(changes(previous, &current), [("".into(), addition.into())]);
    assert_eq!(
        Document::from(current.as_str()).words() - Document::from(previous).words(),
        10
    );
}

#[test]
fn rewritten_words_keep_unicode_boundaries_and_separate_passages() {
    assert_eq!(
        changes(
            "Íñigo ya dormía.\nLa luz era azul.",
            "Íñigo aún leía.\nLa luz era gris."
        ),
        [
            ("ya dormía".into(), "aún leía".into()),
            ("azul".into(), "gris".into())
        ]
    );
    assert_eq!(
        changes("Un faro 🌜 y café.", "Un faro 🌙 y cafe\u{301}."),
        [
            ("🌜".into(), "🌙".into()),
            ("café".into(), "cafe\u{301}".into()),
        ]
    );
    assert_eq!(changes("Agua 👩‍🎨", "Agua 👩‍💻"), [("👩‍🎨".into(), "👩‍💻".into())]);
    assert_eq!(
        changes("Voy.\n¿Y tú?", "Voy, ¿Y tú?"),
        [(".\n".into(), ", ".into())]
    );
}

#[test]
fn empty_and_format_only_versions_have_no_false_text_changes() {
    let plain = Document::from("El faro.");
    let mut bold = plain.clone();
    bold.format(0..2, Mark::Bold, true);
    assert!(bold.changes_since(&plain).passages.is_empty());
    assert!(changes("", "").is_empty());
    assert_eq!(changes("", "El faro."), [("".into(), "El faro.".into())]);
    assert_eq!(changes("🌙", ""), [("🌙".into(), "".into())]);
}

#[test]
fn local_word_edits_remain_precise_in_a_very_long_scene() {
    let long = "En la orilla. ".repeat(20_000);
    assert_eq!(
        changes(
            &format!("{long}Nunca. {long}"),
            &format!("{long}Nadie. {long}")
        ),
        [("Nunca".into(), "Nadie".into())]
    );
    assert_eq!(
        changes(&format!("{long}Fin."), "Fin."),
        [(long.clone(), "".into())]
    );
    assert_eq!(
        changes("Fin.", &format!("Fin. {long}")),
        [("".into(), format!(" {long}"))]
    );
    let rewrite = Document::from("hoy ".repeat(25_000).as_str());
    let original = Document::from("ayer ".repeat(25_000).as_str());
    let diff = rewrite.changes_since(&original);
    assert!(diff.grouped);
    assert_eq!(diff.passages.len(), 1);
}

#[test]
fn offsets_reconstruct_both_sides_at_repeated_words_and_paragraph_breaks() {
    let texts = [
        "",
        "A",
        "A a ",
        "a a a",
        " a A  ",
        "áa\n",
        "🍃",
        "La sal, la sal",
        "Sal\n\nsal.",
        "a\u{301}",
        "a\u{301}a",
        "a\u{301} ",
        "Vera. Vera.",
        "Vera. Nada. Vera.",
    ];
    for a in texts {
        for b in texts {
            let result = changes(a, b);
            assert_eq!(result.is_empty(), a == b);
        }
    }
}
