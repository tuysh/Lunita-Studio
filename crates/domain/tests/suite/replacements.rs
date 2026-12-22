use lunita_domain::{
    Document, Draft, Mark, Query, ReplaceError, Replacements, SearchOptions, Selection,
};
use std::sync::Arc;

fn matches(doc: &Document, term: &str, options: SearchOptions) -> Replacements {
    Replacements::new(
        doc.clone(),
        Arc::new(Query::compile(term, options).unwrap()),
    )
}

#[test]
fn whole_words_and_case_work_together_in_spanish() {
    let doc = Document::from("Mar mar marea MAR ¿mar? mar_2 marÍa mar\u{301} mar-azul 🌙mar.");
    let mut options = SearchOptions::default();
    assert_eq!(matches(&doc, "mar", options).remaining(), 10);
    options.whole_word = true;
    assert_eq!(matches(&doc, "mar", options).remaining(), 6);
    options.case_sensitive = true;
    let mut pass = matches(&doc, "mar", options);
    assert_eq!(pass.remaining(), 4);
    pass.replace_all("río").unwrap();
    assert_eq!(
        pass.body().text(),
        "Mar río marea MAR ¿río? mar_2 marÍa mar\u{301} río-azul 🌙río."
    );
    let literal = Document::from("RiO. Río. Río!");
    let mut pass = matches(&literal, "Río.", options);
    pass.replace_all("$1").unwrap();
    assert_eq!(pass.body().text(), "RiO. $1 Río!");
}

#[test]
fn skip_and_replace_one_then_replace_the_rest_without_recursion() {
    let original = "mar: mar 🌙 MAR, mar";
    let mut draft = Draft::new(Document::from(original));
    let mut pass = matches(draft.body(), "mar", SearchOptions::default());
    assert!(draft.apply_replacement(pass.replace_one(1, "marea").unwrap()));
    assert_eq!(pass.remaining(), 3);
    assert_eq!(pass.range(1), Some(13..16));
    assert!(draft.apply_replacement(pass.replace_one(1, "río").unwrap()));
    assert!(draft.apply_replacement(pass.replace_all("marino").unwrap()));
    assert_eq!(draft.body().text(), "marino: marea 🌙 río, marino");
    assert_eq!(pass.remaining(), 0);
    assert!(matches!(
        pass.replace_all("nada"),
        Err(ReplaceError::Missing)
    ));
    draft.undo();
    assert_eq!(draft.body().text(), "mar: marea 🌙 río, mar");
    draft.undo();
    draft.undo();
    assert_eq!(draft.body().text(), original);
}

#[test]
fn literal_search_resumes_after_edits_and_matches_across_rope_chunks() {
    let phrase = "Árbol 🌔 ".repeat(180);
    let text = format!("{}{phrase}", "mar ".repeat(501));
    let doc = Document::from(text.as_str());
    let long = matches(&doc, &phrase.to_lowercase(), SearchOptions::default());
    assert_eq!(long.range(0), Some(501 * 4..doc.len()));

    let mut pass = matches(&doc, "MAR", SearchOptions::default());
    pass.replace_one(0, "océano").unwrap();
    assert_eq!(pass.range(499), Some(2003..2006));
    pass.replace_all("río").unwrap();
    assert_eq!(
        pass.body().text(),
        format!("océano {}{phrase}", "río ".repeat(500))
    );
}

#[test]
fn every_occurrence_beyond_the_preview_window_is_replaced_in_one_undo_step() {
    let original = "Día de mar y sal. ".repeat(20_000);
    let mut draft = Draft::new(Document::from(original.as_str()));
    draft.select(Selection::caret(12));
    let mut pass = matches(draft.body(), "mar", SearchOptions::default());
    assert_eq!(pass.visible(), 500);
    assert_eq!(pass.remaining(), 20_000);
    let edit = pass.replace_all("río 🌘").unwrap();
    assert!(draft.apply_replacement(edit));
    let expected = original.replace("mar", "río 🌘");
    assert_eq!(draft.body().text(), expected);
    assert_eq!(
        draft.body().words(),
        Document::from(expected.as_str()).words()
    );
    draft.undo();
    assert_eq!(draft.selection(), Selection::caret(12));
    assert_eq!(draft.body().text(), original);
    assert!(!draft.has_undo());
    draft.redo();
    assert_eq!(draft.body().text(), expected);
}

#[test]
fn replacement_preserves_styles_and_recounts_across_removed_boundaries() {
    let mut doc = Document::from("Luz y luz en la isla.");
    doc.format(0..3, Mark::Bold, true);
    doc.format(6..9, Mark::Italic, true);
    doc.format(16..20, Mark::Underline, true);
    let mut pass = matches(&doc, "luz", SearchOptions::default());
    pass.replace_all("La lámpara").unwrap();
    let result = pass.body();
    assert!(result.style_at(9).has(Mark::Bold));
    assert!(!result.style_at(10).has(Mark::Bold));
    assert!(result.style_at(14).has(Mark::Italic));
    assert!(result.style_at(30).has(Mark::Underline));
    assert_eq!(result.words(), 8);
    let mut spaces = matches(result, " ", SearchOptions::default());
    spaces.replace_all("").unwrap();
    assert_eq!(spaces.body().text(), "LalámparayLalámparaenlaisla.");
    assert_eq!(spaces.body().words(), 1);
}

#[test]
fn regex_expands_groups_against_the_original_and_validates_before_editing() {
    let options = SearchOptions {
        regex: true,
        ..Default::default()
    };
    assert!(Query::compile("(", options).is_err());
    let doc = Document::from("Íñigo: 2\nLía: 13\nAna: 345");
    let mut pass = matches(&doc, r"(?m)^(?<quien>\w+): (\d+)$", options);
    assert_eq!(pass.remaining(), 3);
    assert!(matches!(
        pass.replace_all("$unknown"),
        Err(ReplaceError::Capture)
    ));
    assert_eq!(pass.body().text(), doc.text());
    pass.replace_one(0, "$2 · ${quien}").unwrap();
    pass.replace_all("${quien} cobró $$$2").unwrap();
    assert_eq!(
        pass.body().text(),
        "2 · Íñigo\nLía cobró $13\nAna cobró $345"
    );
    let empty = matches(&doc, r"^", options);
    assert_eq!(empty.remaining(), 0);
}

#[test]
fn regex_page_refills_without_rematching_new_text_or_losing_anchors() {
    let options = SearchOptions {
        regex: true,
        ..Default::default()
    };
    let text = "Mar 7\n".repeat(1103);
    let doc = Document::from(text.as_str());
    let mut pass = matches(&doc, r"^Mar (\d+)$", options);
    for _ in 0..510 {
        pass.replace_one(0, "Mar $1$1").unwrap();
    }
    assert_eq!(pass.visible(), 500);
    assert_eq!(pass.remaining(), 593);
    pass.replace_all("Río $1").unwrap();
    assert_eq!(
        pass.body().text(),
        "Mar 77\n".repeat(510) + &"Río 7\n".repeat(593)
    );
}

#[test]
fn a_stale_result_never_overwrites_newer_text_or_formatting() {
    let mut draft = Draft::new(Document::from("La casa azul."));
    let mut pass = matches(draft.body(), "casa", SearchOptions::default());
    let pending = pass.replace_all("luna").unwrap();
    draft.insert("🌗 ", false);
    assert!(!draft.apply_replacement(pending));
    assert_eq!(draft.body().text(), "🌗 La casa azul.");
    let mut pass = matches(draft.body(), "casa", SearchOptions::default());
    let pending = pass.replace_all("luna").unwrap();
    draft.select(Selection { anchor: 5, head: 9 });
    draft.toggle(Mark::Italic);
    assert!(!draft.apply_replacement(pending));
    assert!(draft.body().style_at(6).has(Mark::Italic));
}

#[test]
fn an_identical_replacement_preserves_mixed_styles_and_adds_no_history() {
    let mut doc = Document::from("Vera y Vera");
    doc.format(1..3, Mark::Italic, true);
    let mut pass = matches(&doc, "Vera", SearchOptions::default());
    let mut draft = Draft::new(doc);
    let result = pass.replace_all("Vera").unwrap();
    assert!(!result.changed());
    assert!(draft.apply_replacement(result));
    assert!(!draft.has_undo());
    assert!(draft.body().style_at(2).has(Mark::Italic));
}
