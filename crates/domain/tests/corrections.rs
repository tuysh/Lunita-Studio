use lunita_domain::{Document, Draft, Mark, Selection, Style};

#[test]
fn correction_preserves_mixed_styles_and_undo_returns_to_the_original_cursor() {
    let mut doc = Document::from("🌊 «camion»\n");
    doc.format(3..9, Mark::Italic, true);
    doc.format(6..8, Mark::Bold, true);
    let original = doc.spans().to_vec();
    let mut draft = Draft::new(doc);
    let cursor = Selection::caret(draft.body().len());
    draft.select(cursor);
    assert!(draft.correct(3..9, "camion", "camión"));
    assert_eq!(draft.body().text(), "🌊 «camión»\n");
    assert_eq!(draft.body().spans(), original);
    assert_eq!(draft.selection(), cursor);
    draft.undo();
    assert_eq!(draft.body().text(), "🌊 «camion»\n");
    assert_eq!(draft.selection(), cursor);
    draft.redo();
    assert_eq!(draft.body().text(), "🌊 «camión»\n");
}

#[test]
fn longer_and_shorter_corrections_move_the_cursor_and_style_without_touching_the_space() {
    for (before, after) in [
        ("qeu", "que"),
        ("qe", "que"),
        ("avía", "había"),
        ("holaa", "hola"),
        ("cafe\u{301}e", "café"),
    ] {
        let mut draft = Draft::default();
        draft.toggle(Mark::Bold);
        draft.insert(before, true);
        let n = draft.body().len();
        draft.toggle(Mark::Bold);
        draft.insert(" ", true);
        let end = draft.selection();
        assert!(draft.correct(0..n, before, after));
        assert_eq!(draft.body().text(), format!("{after} "));
        assert_eq!(draft.body().words(), 1);
        let tail = after.chars().count();
        assert_eq!(draft.selection(), Selection::caret(tail + 1));
        assert_eq!(
            draft.last_splice().unwrap().map_selection(end),
            draft.selection()
        );
        assert!((0..tail).all(|i| draft.body().style_at(i).has(Mark::Bold)));
        assert_eq!(draft.body().style_at(tail), Style::default());
        assert_eq!(draft.style(), Style::default());
        draft.undo();
        assert_eq!(draft.body().text(), format!("{before} "));
        assert_eq!(draft.selection(), end);
    }
}

#[test]
fn stale_or_unchanged_corrections_have_no_effect_and_duplicates_are_undoable() {
    let mut draft = Draft::new(Document::from("la la luz"));
    for (at, expected, replacement) in [
        (0..2, "el", "él"),
        (4..90, "la", ""),
        (2..2, "", "la"),
        (3..5, "la", "la"),
    ] {
        assert!(!draft.correct(at, expected, replacement));
    }
    assert!(!draft.has_undo());
    let selection = Selection { anchor: 3, head: 5 };
    draft.select(selection);
    assert!(draft.correct(2..5, " la", ""));
    assert_eq!(draft.body().text(), "la luz");
    assert_eq!(draft.body().words(), 2);
    assert_eq!(draft.selection(), Selection::caret(2));
    draft.undo();
    assert_eq!(draft.selection(), selection);
    assert_eq!(draft.body().text(), "la la luz");
}
