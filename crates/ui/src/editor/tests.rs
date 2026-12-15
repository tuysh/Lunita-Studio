use super::*;
use gpui_kit::{
    TestAppContext,
    base::Root,
    size,
    test::{TestInput, TestWindowExt},
};
use lunita_domain::{Kind, Project};

#[gpui_kit::test]
fn keyboard_clipboard_and_marked_ranges(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let mut view = None;
    let window = cx.open_window(size(px(950.), px(720.)), |w, cx: &mut Context<Root>| {
        let mut p = Project::new("La costa").unwrap();
        let id = p.add(Id::MANUSCRIPT, Kind::Text, "Primera escena").unwrap();
        let book = cx.new(|_| Workspace::new(p, id, Document::default()));
        let editor = cx.new(|cx| Editor::new(book, Preferences::default(), cx));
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
        let editor = cx.new(|cx| Editor::new(book, Preferences::default(), cx));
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
