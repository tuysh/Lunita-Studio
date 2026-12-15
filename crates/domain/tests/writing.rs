use lunita_domain::{Document, Draft, Mark, Selection, Span, Style};
use unicode_segmentation::UnicodeSegmentation;

#[test]
fn cursor_crosses_clusters_and_rope_leaves() {
    let text = "Árbol, n\u{303} 👩🏽‍🚀 👨‍👧‍👧 🌑 🇲🇽 ".repeat(200);
    let doc = Document::from(text.as_str());
    let mut at = 0;
    for cluster in text.graphemes(true) {
        let end = at + cluster.chars().count();
        assert_eq!(doc.boundary(at, true), end, "{at} {cluster}");
        assert_eq!(doc.boundary(end, false), at, "{end} {cluster}");
        assert_eq!(doc.from_utf16(doc.to_utf16(at)), at);
        at = end;
    }
    assert_eq!(doc.boundary(at, true), at);
    assert_eq!(doc.boundary(0, false), 0);
}

#[test]
fn backwards_selection_restored_on_undo() {
    let mut draft = Draft::new(Document::from("La niebla"));
    let selected = Selection { anchor: 9, head: 3 };
    draft.select(selected);
    draft.insert("luna 🌘", false);
    assert_eq!(draft.body().text(), "La luna 🌘");
    draft.undo();
    assert_eq!(draft.selection(), selected);
    assert_eq!(draft.body().text(), "La niebla");
    draft.redo();
    draft.erase(false, false);
    assert_eq!(draft.body().text(), "La luna ");
    assert!(!draft.has_redo());
}

#[test]
fn formatting_stays_in_character_coordinates() {
    let mut draft = Draft::new(Document::from("El día 🌊"));
    draft.select(Selection { anchor: 3, head: 6 });
    draft.toggle(Mark::Bold);
    draft.select(Selection { anchor: 4, head: 8 });
    draft.toggle(Mark::Italic);
    assert_eq!(draft.body().spans().len(), 3);
    draft.select(Selection::caret(5));
    draft.insert("í", true);
    assert_eq!(draft.body().text(), "El díía 🌊");
    assert!(draft.body().style_at(5).has(Mark::Italic));
    assert!(draft.body().style_at(5).has(Mark::Bold));
    draft.undo();
    assert!(draft.body().style_at(3).has(Mark::Bold));
    draft.select(Selection { anchor: 3, head: 8 });
    draft.insert("", false);
    assert!(draft.body().spans().is_empty());
}

#[test]
fn corrupt_spans_are_rejected() {
    let bold = Style::default().with(Mark::Bold, true);
    assert!(Style::from_bits(200).is_err());
    assert!(Document::from_parts("día", vec![Span::new(0..4, bold)]).is_err());
    assert!(
        Document::from_parts("día", vec![Span::new(0..2, bold), Span::new(1..3, bold)]).is_err()
    );
}

#[test]
fn word_count_matches_full_recount_after_mixed_edits() {
    let mut seed = 51_u64;
    let mut draft = Draft::default();
    for i in 0..10_000 {
        let mut random = |len| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            ((seed >> 24) as usize) % len
        };
        let len = draft.body().len() + 1;
        let at = random(len);
        draft.select(Selection {
            anchor: at,
            head: if i % 7 == 2 { random(len) } else { at },
        });
        match random(8) {
            0 => draft.erase(false, false),
            1 => draft.undo(),
            2 => draft.redo(),
            3 => draft.toggle(Mark::Italic),
            _ => draft.insert(["dos", "á", " ", "—", "luz.\n", " 🐋 "][random(6)], false),
        }
        let doc = draft.body();
        let check = Document::from_parts(&doc.text(), doc.spans().to_vec()).unwrap();
        assert_eq!(doc.words(), check.words(), "{}", doc.text());
    }
}

#[test]
fn line_ranges_exclude_breaks_but_preserve_blank_lines() {
    let doc = Document::from("mañana\n\nluz\n");
    assert_eq!(doc.lines(), 4);
    assert_eq!(doc.line_range(0), 0..6);
    assert_eq!(doc.line_range(1), 7..7);
    assert_eq!(doc.line_range(3), doc.len()..doc.len());
}

#[test]
fn large_paste_is_a_single_undo_step() {
    let mut draft = Draft::new(Document::from("Original."));
    let pasted = "luna azul y lejana\n".repeat(12500);
    draft.insert(&pasted, false);
    assert_eq!(draft.body().words(), 50001);
    draft.undo();
    assert_eq!(draft.body().text(), "Original.");
    draft.redo();
    assert_eq!(draft.body().text(), format!("{pasted}Original."));
}

#[test]
fn undo_groups_only_contiguous_typing() {
    let mut draft = Draft::default();
    for c in ["L", "u", "n", "a"] {
        draft.insert(c, true);
    }
    draft.undo();
    assert!(draft.body().is_empty());
    draft.redo();
    draft.select(Selection::caret(0));
    draft.insert("🌙", false);
    draft.undo();
    assert_eq!(draft.body().text(), "Luna");
}

#[test]
fn composing_undo_restores_original_selection_once() {
    let mut draft = Draft::new(Document::from("Vera al sol"));
    let before = Selection {
        anchor: 11,
        head: 8,
    };
    draft.select(before);
    draft.compose(before.range(), "u", false);
    draft.compose(8..9, "um", true);
    draft.compose(8..10, "海", true);
    assert_eq!(draft.body().text(), "Vera al 海");
    draft.undo();
    assert_eq!(draft.body().text(), "Vera al sol");
    assert_eq!(draft.selection(), before);
    assert!(!draft.has_undo());
    draft.redo();
    assert_eq!(draft.body().text(), "Vera al 海");
}

#[test]
fn independent_cursor_tracks_typing_formatting_undo_and_redo() {
    let mut d = Draft::new(Document::from("Un mar azul"));
    let mut bookmark = Selection {
        anchor: 7,
        head: 11,
    };
    d.select(Selection::caret(3));
    for ch in ["s", "ú", "p", "e", "r"] {
        d.insert(ch, true);
        bookmark = d.last_splice().unwrap().map_selection(bookmark);
    }
    assert_eq!(d.body().slice(bookmark.range()), "azul");
    d.undo();
    bookmark = d.last_splice().unwrap().map_selection(bookmark);
    assert_eq!(
        bookmark,
        Selection {
            anchor: 7,
            head: 11
        }
    );
    d.redo();
    bookmark = d.last_splice().unwrap().map_selection(bookmark);
    assert_eq!(d.body().slice(bookmark.range()), "azul");
    d.select(Selection { anchor: 1, head: 6 });
    d.toggle(Mark::Italic);
    assert!(d.last_splice().is_none());
    d.undo();
    assert!(d.last_splice().is_none());
    d.compose(0..2, "v", false);
    d.compose(0..1, "Vera", true);
    d.undo();
    assert_eq!(d.last_splice().unwrap().map(10), 8);
}

#[test]
fn rich_paste_validates_before_editing_and_preserves_adjacent_styles() {
    let mut draft = Draft::new(Document::from("La casa roja"));
    draft.select(Selection {
        anchor: 8,
        head: 12,
    });
    draft.toggle(Mark::Bold);
    let range = Selection { anchor: 7, head: 3 };
    draft.select(range);
    let style = Style::default().with(Mark::Italic, true);
    let revision = draft.revision();
    assert!(
        draft
            .paste_formatted("a", vec![Span::new(0..2, style)])
            .is_err()
    );
    assert_eq!(draft.revision(), revision);
    assert_eq!(draft.selection(), range);
    draft
        .paste_formatted("luna 🌙", vec![Span::new(0..4, style)])
        .unwrap();
    assert_eq!(draft.body().text(), "La luna 🌙 roja");
    assert!(draft.body().style_at(5).has(Mark::Italic));
    assert_eq!(draft.body().style_at(8), Style::default());
    assert!(draft.body().style_at(10).has(Mark::Bold));
    draft.undo();
    assert_eq!(draft.body().text(), "La casa roja");
    assert_eq!(draft.selection(), range);
    draft.redo();
    assert_eq!(draft.body().text(), "La luna 🌙 roja");
}
