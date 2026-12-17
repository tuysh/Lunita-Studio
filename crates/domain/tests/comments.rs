use lunita_domain::{
    Comments, Document, Draft, Mark, Query, Replacements, SearchOptions, Selection,
};
use std::{ops::Range, sync::Arc};

fn edit(d: &mut Draft, range: Range<usize>, text: &str) {
    d.select(Selection {
        anchor: range.start,
        head: range.end,
    });
    d.insert(text, false);
}
fn annotated(text: &str, r: Range<usize>) -> Draft {
    let mut d = Draft::new(Document::from(text));
    let mut notes = Comments::default();
    notes.add(d.body(), r, "Revisar").unwrap();
    d.sync_comments(&notes);
    d
}
fn fragment(d: &Draft) -> Option<String> {
    d.comments()
        .get(1)
        .and_then(|c| c.range())
        .map(|r| d.body().slice(r))
}

#[test]
fn selection_follows_both_edges_inside_edits_and_undo_without_reviving_deleted_notes() {
    let mut d = annotated("🌙 Una isla.", 2..10);
    edit(&mut d, 2..2, "¡");
    edit(&mut d, 11..11, "!");
    assert_eq!(fragment(&d).as_deref(), Some("Una isla"));
    edit(&mut d, 7..7, "nueva ");
    assert_eq!(fragment(&d).as_deref(), Some("Una nueva isla"));
    edit(&mut d, 3..17, "Nuestra isla");
    assert_eq!(fragment(&d).as_deref(), Some("Nuestra isla"));
    edit(&mut d, 0..16, "");
    assert!(fragment(&d).is_none());
    assert_eq!(d.comments().get(1).unwrap().excerpt(), "Una isla");
    let mut notes = d.comments().clone();
    notes.edit(1, "Otro final").unwrap();
    notes.resolve(1, true).unwrap();
    d.sync_comments(&notes);
    d.undo();
    assert_eq!(fragment(&d).as_deref(), Some("Nuestra isla"));
    assert!(d.comments().get(1).unwrap().resolved());
    assert_eq!(d.comments().get(1).unwrap().note(), "Otro final");
    d.redo();
    assert_eq!(fragment(&d), None);
    notes.remove(1).unwrap();
    d.sync_comments(&notes);
    d.undo();
    assert!(d.comments().all().is_empty());
}

#[test]
fn restoring_a_version_cannot_move_notes_to_unrelated_text_and_reanchoring_is_explicit() {
    let mut d = annotated("Una isla", 0..8);
    d.restore(Document::from("Un faro"));
    assert_eq!(fragment(&d), None);
    d.undo();
    assert_eq!(fragment(&d).as_deref(), Some("Una isla"));
    d.redo();
    let mut notes = d.comments().clone();
    let key = notes.attach(1, d.body(), 3..7).unwrap();
    d.sync_comments(&notes);
    assert_eq!(d.comments().get(key).unwrap().excerpt(), "faro");
    d.select(Selection { anchor: 3, head: 7 });
    d.toggle(Mark::Bold);
    d.undo();
    assert_eq!(d.comments().get(key).unwrap().range(), Some(3..7));
    d.undo();
    assert_eq!(d.comments().get(key).unwrap().range(), None);
}

#[test]
fn a_streamed_batch_maps_overlapping_and_deleted_passages_like_sequential_replacements() {
    let source = "al mar y al mar otra vez. mar fin.";
    let doc = Document::from(source);
    let mut notes = Comments::default();
    for start in 0..doc.len() {
        for end in start + 1..=doc.len() {
            if !doc.slice(start..end).trim().is_empty() {
                notes.add(&doc, start..end, "Nota").unwrap();
            }
        }
    }
    for change in ["", "olas", "río verde 🌙", "mar"] {
        let mut all = Draft::new(doc.clone());
        all.sync_comments(&notes);
        let mut single = Draft::new(doc.clone());
        single.sync_comments(&notes);
        let term = Arc::new(Query::compile("mar", SearchOptions::default()).unwrap());
        let mut pass = Replacements::new(doc.clone(), term);
        let mut other = pass.clone();
        let replaced = pass.replace_with_comments(change, Some(&notes)).unwrap();
        assert!(all.apply_replacement(replaced));
        while other.remaining() > 0 {
            assert!(single.apply_replacement(other.replace_one(0, change).unwrap()));
        }
        assert_eq!(single.body().text(), all.body().text());
        for (a, b) in single.comments().all().iter().zip(all.comments().all()) {
            assert_eq!(a.range(), b.range(), "{} for {change}", a.excerpt());
        }
        all.undo();
        assert_eq!(all.comments(), &notes);
        all.redo();
        assert_eq!(all.comments(), single.comments());
    }
}

#[test]
fn a_batch_prepared_before_a_note_was_added_cannot_detach_it() {
    let mut d = annotated("mar isla mar", 4..8);
    let mut pass = Replacements::new(
        d.body().clone(),
        Arc::new(Query::compile("mar", SearchOptions::default()).unwrap()),
    );
    assert!(!d.apply_replacement(pass.replace_all("sol").unwrap()));
    assert_eq!(d.body().text(), "mar isla mar");
    assert_eq!(fragment(&d).as_deref(), Some("isla"));
    assert!(!d.has_undo());
}

#[test]
fn offsets_survive_replacements_beyond_the_visible_match_window() {
    let source = format!("{}🌙 Luz{}", "mar ".repeat(1000), " mar".repeat(1400));
    let mut d = annotated(&source, 4000..4005);
    let mut pass = Replacements::new(
        d.body().clone(),
        Arc::new(Query::compile("mar", SearchOptions::default()).unwrap()),
    );
    let edit = pass
        .replace_with_comments("lago", Some(d.comments()))
        .unwrap();
    assert!(d.apply_replacement(edit));
    assert_eq!(fragment(&d).as_deref(), Some("🌙 Luz"));
    assert_eq!(d.comments().get(1).unwrap().range(), Some(5000..5005));
    d.undo();
    assert_eq!(d.comments().get(1).unwrap().range(), Some(4000..4005));
}

#[test]
fn retyping_a_selection_tracks_the_whole_word_and_undo_treats_it_as_one_edit() {
    let mut d = annotated("Una isla.", 4..8);
    d.select(Selection { anchor: 4, head: 8 });
    for ch in ["p", "l", "a", "y", "a"] {
        d.insert(ch, true);
    }
    assert_eq!(fragment(&d).as_deref(), Some("playa"));
    d.insert(" ", true);
    d.insert("a", true);
    assert_eq!(fragment(&d).as_deref(), Some("playa"));
    d.undo();
    d.undo();
    d.undo();
    assert_eq!(fragment(&d).as_deref(), Some("isla"));
    d.redo();
    assert_eq!(fragment(&d).as_deref(), Some("playa"));
}
