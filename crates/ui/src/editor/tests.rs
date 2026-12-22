use super::*;
use gpui_kit::{
    ScrollDelta, TestAppContext,
    base::Root,
    size,
    test::{TestInput, TestWindowExt},
};
use lunita_domain::{Kind, Project};

#[gpui_kit::test]
fn scrolling_past_the_top_keeps_the_whole_viewport_filled(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let mut view = None;
    let text = "Vuelven los barcos al puerto.\n".repeat(80);
    let window = cx.open_window(size(px(950.), px(720.)), |w, cx: &mut Context<Root>| {
        let mut p = Project::new("La costa").unwrap();
        let id = p.add(Id::MANUSCRIPT, Kind::Text, "El puerto").unwrap();
        let book = cx.new(|_| Workspace::new(p, id, Document::from(text.as_str())));
        let editor = cx.new(|cx| {
            Editor::new(
                book,
                lunita_proofreading::Spanish::shared(),
                Preferences::default(),
                cx,
            )
        });
        view = Some(editor.clone());
        Root::new(editor, w, cx)
    });
    let editor = view.unwrap();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        let visible = |cx: &App| editor.read(cx).frame.as_ref().unwrap().visible_range();
        let top = visible(cx);
        assert!(top.start == 0 && top.end > 100);
        let mut scroll = |delta, cx: &mut App| {
            editor.update(cx, |e, cx| {
                e.scroll(
                    &ScrollEvent {
                        delta,
                        ..Default::default()
                    },
                    w,
                    cx,
                );
            });
            // A second paint would hide a gap left by the scroll event.
            w.render_frame(cx);
            visible(cx)
        };
        let pixels = |y| ScrollDelta::Pixels(point(px(0.), px(y)));
        let wheel = ScrollDelta::Lines(point(0., 3.));
        for delta in [wheel, pixels(0.5), pixels(320.), pixels(1500.), wheel] {
            assert_eq!(scroll(delta, cx), top, "{delta:?}");
        }
        assert!(scroll(pixels(-380.), cx).start > 0);
        assert_eq!(scroll(pixels(1500.), cx), top);
        let bottom = scroll(pixels(-5000.), cx);
        assert_eq!(bottom.end, text.chars().count());
        assert_eq!(scroll(pixels(-320.), cx), bottom);
    })
    .unwrap();
}

#[gpui_kit::test]
fn keyboard_clipboard_and_marked_ranges(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let mut view = None;
    let window = cx.open_window(size(px(950.), px(720.)), |w, cx: &mut Context<Root>| {
        let mut p = Project::new("La costa").unwrap();
        let id = p.add(Id::MANUSCRIPT, Kind::Text, "Primera escena").unwrap();
        let book = cx.new(|_| Workspace::new(p, id, Document::default()));
        let editor = cx.new(|cx| {
            Editor::new(
                book,
                lunita_proofreading::Spanish::shared(),
                Preferences::default(),
                cx,
            )
        });
        editor.focus_handle(cx).focus(w, cx);
        view = Some(editor.clone());
        Root::new(editor, w, cx)
    });
    let editor = view.unwrap();
    let body = |cx: &App| editor.read(cx).snapshot(cx).unwrap().0.text();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        w.input("La niña ", cx);
        assert_eq!(body(cx), "La niña ");
        let bounds = editor.read(cx).frame.as_ref().unwrap().bounds;
        {
            let mut ime = TestInput::new(ElementInputHandler::new(bounds, editor.clone()), w);
            ime.compose_text(None, "u", Some(1..1), cx);
            assert_eq!(ime.marked_text_range(cx), Some(8..9));
            ime.compose_text(None, "umi", Some(3..3), cx);
            assert_eq!(ime.marked_text_range(cx), Some(8..11));
            ime.commit_text("海", cx);
            assert_eq!(ime.marked_text_range(cx), None);
            assert_eq!(ime.selected_text_range(cx).unwrap().range, 9..9);
        }
        assert_eq!(body(cx), "La niña 海");
        w.press("ctrl-z", cx);
        assert_eq!(body(cx), "La niña ");
        let pasted = "👩🏽‍🚀\r\nLa luna.\r\n".repeat(1500);
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(pasted.clone()));
        w.press("ctrl-v", cx);
        assert_eq!(
            body(cx),
            format!("La niña {}", pasted.replace("\r\n", "\n"))
        );
        w.press("ctrl-z", cx);
        assert_eq!(body(cx), "La niña ");
        w.input("👩🏽‍🚀", cx);
        w.press("backspace", cx);
        assert_eq!(body(cx), "La niña ");

        w.press("ctrl-a", cx);
        w.press("ctrl-b", cx);
        w.press("ctrl-c", cx);
        w.press("ctrl-end", cx);
        w.press("ctrl-b", cx);
        w.input("y ", cx);
        w.press("ctrl-v", cx);
        assert_eq!(body(cx), "La niña y La niña ");
        let bold = |cx: &App| {
            editor
                .read(cx)
                .snapshot(cx)
                .unwrap()
                .0
                .style_at(12)
                .has(Mark::Bold)
        };
        assert!(bold(cx));
        w.press("ctrl-z", cx);
        assert_eq!(body(cx), "La niña y ");
        w.press("ctrl-shift-v", cx);
        assert_eq!(body(cx), "La niña y La niña ");
        assert!(!bold(cx));
    })
    .unwrap();
}

#[gpui_kit::test]
fn discarded_text_can_be_copied_but_not_changed_by_a_stale_input_handler(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let mut view = None;
    let window = cx.open_window(size(px(980.), px(680.)), |w, cx: &mut Context<Root>| {
        let mut p = Project::new("El puerto").unwrap();
        let id = p.add(Id::MANUSCRIPT, Kind::Text, "Mar").unwrap();
        let book = cx.new(|_| Workspace::new(p, id, Document::from("Isla 海")));
        let editor = cx.new(|cx| {
            Editor::new(
                book,
                lunita_proofreading::Spanish::shared(),
                Preferences::default(),
                cx,
            )
        });
        editor.focus_handle(cx).focus(w, cx);
        view = Some(editor.clone());
        Root::new(editor, w, cx)
    });
    let editor = view.unwrap();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        let book = editor.read(cx).book.clone();
        let id = editor.read(cx).id;
        let bounds = editor.read(cx).frame.as_ref().unwrap().bounds;
        let handler = ElementInputHandler::new(bounds, editor.clone());
        book.update(cx, |b, _| {
            b.relocate(id, lunita_domain::Location::end(Id::TRASH))
                .unwrap()
        });
        let revision = book.read(cx).revision();
        let mut ime = TestInput::new(handler, w);
        ime.compose_text(None, "x", Some(1..1), cx);
        ime.commit_text("mar", cx);
        assert!(ime.marked_text_range(cx).is_none());
        editor.update(cx, |e, cx| e.show(id, cx));
        w.render_frame(cx);
        w.press("ctrl-a", cx);
        w.press("ctrl-c", cx);
        assert_eq!(
            cx.read_from_clipboard().unwrap().text().as_deref(),
            Some("Isla 海")
        );
        for key in [
            "ctrl-x",
            "ctrl-b",
            "ctrl-v",
            "ctrl-shift-v",
            "ctrl-z",
            "delete",
            "backspace",
            "enter",
        ] {
            w.press(key, cx);
        }
        assert_eq!(book.read(cx).current().unwrap().body().text(), "Isla 海");
        assert_eq!(book.read(cx).revision(), revision);
        book.update(cx, |b, _| b.restore(id).unwrap());
        editor.update(cx, |e, cx| e.show(id, cx));
        w.render_frame(cx);
        w.input("Restaurada", cx);
        assert_eq!(book.read(cx).current().unwrap().body().text(), "Restaurada");
    })
    .unwrap();
}

#[gpui_kit::test]
fn autocorrection_respects_input_source_history_and_editor_state(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let mut view = None;
    let window = cx.open_window(size(px(940.), px(680.)), |w, cx: &mut Context<Root>| {
        let mut p = Project::new("El bosque").unwrap();
        let id = p.add(Id::MANUSCRIPT, Kind::Text, "Escena").unwrap();
        let book = cx.new(|_| Workspace::new(p, id, Document::default()));
        let editor = cx.new(|cx| {
            Editor::new(
                book,
                lunita_proofreading::Spanish::shared(),
                {
                    let mut prefs = Preferences::default();
                    prefs.autocorrect = true;
                    prefs
                },
                cx,
            )
        });
        editor.focus_handle(cx).focus(w, cx);
        view = Some(editor.clone());
        Root::new(editor, w, cx)
    });
    let editor = view.unwrap();
    let body = |cx: &App| editor.read(cx).snapshot(cx).unwrap().0.text();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        let type_word = |w: &mut Window, cx: &mut App| {
            for letter in ["a", "r", "b", "o", "l"] {
                w.input(letter, cx);
            }
        };
        type_word(w, cx);
        let before = editor.read(cx).spelling_target(cx).unwrap();
        w.input(" ", cx);
        assert_eq!(body(cx), "árbol ");
        assert_eq!(editor.read(cx).position(), Selection::caret(6));
        assert!(editor.read(cx).recent_fix.is_some());
        w.press("ctrl-z", cx);
        assert_eq!(body(cx), "arbol ");
        assert!(editor.read(cx).recent_fix.is_none());
        // The same text may reappear after undo. Never apply stale advice.
        assert!(!editor.update(cx, |e, cx| e.correct(before, 0..5, "arbol", "árbol", w, cx)));
        w.press("ctrl-shift-z", cx);
        assert_eq!(body(cx), "árbol ");
        type_word(w, cx);
        w.input(",", cx);
        w.press("enter", cx);
        assert_eq!(body(cx), "árbol árbol,\n");
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("arbol".to_string()));
        w.press("ctrl-v", cx);
        w.input(" ", cx);
        type_word(w, cx);
        w.press("left", cx);
        w.press("right", cx);
        w.input(" ", cx);
        let bounds = editor.read(cx).frame.as_ref().unwrap().bounds;
        let mut ime = TestInput::new(ElementInputHandler::new(bounds, editor.clone()), w);
        ime.compose_text(None, "arb", Some(3..3), cx);
        ime.commit_text("arbol", cx);
        w.input(" ", cx);
        assert_eq!(body(cx), "árbol árbol,\narbol arbol arbol ");
        let book = editor.read(cx).book.clone();
        book.update(cx, |b, _| b.learn_word("Arbol").unwrap());
        type_word(w, cx);
        w.input(" ", cx);
        let current = editor.read(cx).spelling_target(cx).unwrap();
        editor.update(cx, |e, cx| {
            e.locked = true;
            assert!(!e.correct(current, 13..18, "arbol", "árbol", w, cx));
        });
        assert_eq!(body(cx), "árbol árbol,\narbol arbol arbol arbol ");
    })
    .unwrap();
}
