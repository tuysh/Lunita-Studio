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

#[test]
fn every_selection_and_splice_matches_a_standalone_recount() {
    for text in [
        "",
        "n",
        "  ¡Luz! ",
        "a\u{301}rbol\nnoche🌙azul",
        "七月 海岸\n😀2.3",
    ] {
        let body = Document::from(text);
        for start in 0..=body.len() {
            for end in start..=body.len() {
                let selected = body.slice(start..end);
                assert_eq!(
                    body.words_in(start..end),
                    Document::from(selected.as_str()).words()
                );
                for replacement in ["", "ña", " X ", "—🌙"] {
                    let mut draft = Draft::new(body.clone());
                    draft.select(Selection {
                        anchor: end,
                        head: start,
                    });
                    draft.insert(replacement, false);
                    let expected = format!(
                        "{}{}{}",
                        body.slice(0..start),
                        replacement,
                        body.slice(end..body.len())
                    );
                    assert_eq!(
                        draft.body().words(),
                        Document::from(expected.as_str()).words(),
                        "{text:?} {start}..{end} {replacement:?}"
                    );
                    assert_eq!(draft.body().text(), expected);
                }
            }
        }
    }
}

#[test]
fn long_replacement_retains_styles_at_the_edges_and_undo_restores_the_selection() {
    let text = "Árbol luna 🌙 y mar\n".repeat(5000);
    let mut body = Document::from(text.as_str());
    let end = body.len() - 2;
    body.format(0..body.len(), Mark::Bold, true);
    body.format(15..end - 10, Mark::Italic, true);
    let selection = Selection {
        anchor: end,
        head: 1,
    };
    assert_eq!(body.words_in(0..body.len()), 20_000);
    assert_eq!(body.words_in(selection.range()), 20_000);
    let mut draft = Draft::new(body);
    draft.select(selection);
    draft.paste_formatted(" mar ", vec![]).unwrap();
    assert_eq!(draft.body().text(), "Á mar r\n");
    assert_eq!(draft.body().words(), 3);
    assert!(draft.body().style_at(0).has(Mark::Bold));
    assert!(!draft.body().style_at(3).has(Mark::Bold));
    assert!(draft.body().style_at(6).has(Mark::Bold));
    draft.undo();
    assert_eq!(draft.body().text(), text);
    assert_eq!(draft.selection(), selection);
    assert!(draft.body().style_at(100).has(Mark::Italic));
    draft.redo();
    assert_eq!(draft.body().text(), "Á mar r\n");
}

#[test]
fn pictures_follow_unicode_edits_replace_all_and_undo() {
    use lunita_domain::{
        Document, Draft, Illustration, Pattern, PictureFormat, Query, Replacements, Selection,
    };
    let mut d = Draft::new(Document::from("SolSol"));
    let picture = Illustration::new(vec![1], PictureFormat::Png, 1, 1);
    d.select(Selection::caret(3));
    d.insert_picture(picture.clone());
    assert_eq!(d.body().text(), "Sol\n\u{fffc}\nSol");
    assert_eq!(d.body().pictures()[&4], picture);
    assert_eq!(d.selection().head, 6);
    d.undo();
    assert!(d.body().pictures().is_empty());
    assert_eq!(d.body().text(), "SolSol");
    d.redo();
    d.select(Selection::caret(0));
    d.insert("🌙", false);
    let mut plan = Replacements::new(d.body().clone(), Query::Literal(Pattern::new("Sol")).into());
    assert!(d.apply_replacement(plan.replace_all("Noche").unwrap()));
    assert_eq!(d.body().pictures()[&7], picture);
    d.select(Selection::caret(7));
    d.erase(true, false);
    assert!(d.body().pictures().is_empty());
    d.undo();
    assert_eq!(d.body().pictures()[&7], picture);
    d.undo();
    assert_eq!(d.body().pictures()[&5], picture);
}

#[test]
fn picture_format_is_local_proportional_and_undoable() {
    use lunita_domain::{Draft, Illustration, PictureAlignment, PictureFormat, Selection};
    let original = Illustration::new(vec![1, 2, 3], PictureFormat::Png, 300, 200);
    let mut d = Draft::default();
    d.insert_picture(original.clone());
    d.insert_picture(original.clone());
    let before = d.body().clone();
    let mut layout = original.layout.with_width(Some(50));
    layout.alignment = PictureAlignment::Right;
    let revision = d.revision();
    d.format_picture(layout);
    assert_eq!(d.revision(), revision);
    d.select(Selection { anchor: 1, head: 0 });
    d.format_picture(layout);
    d.format_picture(layout);
    assert_eq!(d.revision(), revision + 1);
    assert_eq!(d.last_splice(), None);
    let picture = &d.body().pictures()[&0];
    assert_eq!(picture.key(), original.key());
    assert_eq!(picture.fitted_size(900., 1200., 1.), (450., 300.));
    assert_eq!(picture.fitted_size(900., 100., 1.), (150., 100.));
    assert_eq!(d.body().pictures()[&2], original);
    assert_eq!(d.body().text(), before.text());
    assert_eq!(d.body().changes_since(&before).passages[0].current, 0..1);
    d.undo();
    assert_eq!(d.body().pictures(), before.pictures());
    d.redo();
    assert_eq!(d.body().pictures()[&0].layout, layout);
    assert_eq!(PictureAlignment::Left.offset(300.), 0.);
    assert_eq!(PictureAlignment::Center.offset(300.), 150.);
    assert_eq!(PictureAlignment::Right.offset(300.), 300.);
}
