//! The selection controls are part of the active page. Resolve their hit
//! targets in the same prepaint as the text, including during a scroll or
//! resize. Painting them as a separate window would also steal IME focus.
use super::{Command, Editor, Frame, Page};
use crate::widgets::icon;
use gpui_kit::{
    AnyElement, App, AvailableSpace, Bounds, Entity, MouseButton, Pixels, Point, Role, Size,
    TestSupportExt as _, Window,
    component::{
        ActiveTheme,
        button::{Button, ButtonCustomVariant, ButtonVariants},
        h_flex,
    },
    point,
    prelude::*,
    rems, rgb,
};
use lunita_domain::Mark;

fn position(
    page: Bounds<Pixels>,
    first: Bounds<Pixels>,
    last: Bounds<Pixels>,
    bar: Size<Pixels>,
    gap: Pixels,
) -> Option<Point<Pixels>> {
    let lo = page.left() + gap;
    let hi = page.right() - gap - bar.width;
    if hi < lo || last.bottom() <= page.top() || first.top() >= page.bottom() {
        return None;
    }
    let (line, top) = if first.top() >= page.top() + bar.height + gap * 2. {
        (first, first.top() - gap - bar.height)
    } else if last.bottom() + bar.height + gap * 2. <= page.bottom() {
        (last, last.bottom() + gap)
    } else {
        // A very long selection can fill the entire pane. Keep it readable.
        return None;
    };
    let x = (line.center().x - bar.width * 0.5).clamp(lo, hi);
    Some(point(x, top))
}

pub(super) fn prepaint(
    editor: &Entity<Editor>,
    page: &Page,
    frame: &Frame,
    w: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let e = editor.read(cx);
    if page.read_only
        || page.selected.is_empty()
        || (page.selected.range().len() == 1
            && page
                .doc
                .pictures()
                .contains_key(&page.selected.range().start))
        || e.selecting
        || e.tools_dismissed
        || page.marked.is_some()
        || !e.focus.is_focused(w)
    {
        return None;
    }
    let rects = frame.rectangles(&page.doc, page.selected.range());
    let first = *rects.first()?;
    let last = *rects.last()?;
    let style = e.book.read(cx).draft(e.id)?.style();
    let dark = cx.theme().is_dark();
    let paper = if dark { rgb(0xf3eef6) } else { rgb(0x302d31) };
    let ink = if dark { rgb(0x302d31) } else { rgb(0xffffff) };
    let base = ButtonCustomVariant::new(cx)
        .foreground(ink.into())
        .hover(cx.theme().primary.opacity(0.42))
        .active(cx.theme().primary);
    let mut row = h_flex()
        .id("selection-tools")
        .role(Role::Group)
        .aria_label("Formato de la selección")
        .test_support()
        .occlude()
        .cursor_default()
        .rounded_lg()
        .shadow_md()
        .bg(paper)
        .px_1()
        .py_0p5()
        .on_mouse_down(MouseButton::Left, |_, w, cx| {
            w.prevent_default();
            cx.stop_propagation();
        });
    for (mark, symbol, title) in [
        (Mark::Bold, "bold", "Negrita · Ctrl+B"),
        (Mark::Italic, "italic", "Cursiva · Ctrl+I"),
        (Mark::Underline, "underline", "Subrayado · Ctrl+U"),
    ] {
        let owner = editor.downgrade();
        let active = style.has(mark);
        let color = if active { base.color(ink.into()) } else { base };
        row = row.child(
            Button::new(gpui_kit::SharedString::from(format!("selection-{symbol}")))
                .custom(color)
                .tab_stop(false)
                .size(rems(1.77))
                .p_0()
                .aria_selected(active)
                .accessibility_label(title)
                .tooltip(title)
                .icon(icon(symbol))
                .on_click(move |_, w, cx| {
                    _ = owner.update(cx, |editor, cx| {
                        editor.command(Command::Toggle(mark), w, cx);
                    });
                }),
        );
    }
    let mut row = row
        .child(
            Button::new("comment-selection")
                .custom(base)
                .tab_stop(false)
                .size(rems(1.77))
                .p_0()
                .accessibility_label("Comentar selección")
                .tooltip("Comentar selección")
                .icon(icon("message-square"))
                .on_click(|_, w, cx| w.dispatch_action(Box::new(crate::studio::NewComment), cx)),
        )
        .into_any_element();
    let size = row.layout_as_root(AvailableSpace::min_size(), w, cx);
    let mut anchor = position(frame.bounds, first, last, size, w.rem_size() * 0.38)?;
    if let Some(y) = frame.selection_gap(first.top(), last.bottom(), size.height) {
        anchor.y = y;
    }
    row.prepaint_at(anchor, w, cx);
    Some(row)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{px, size};

    #[test]
    fn avoids_the_selection_on_every_edge_and_stays_in_its_pane() {
        let page = Bounds::new(point(px(300.), px(60.)), size(px(350.), px(248.)));
        let line = |x, y| Bounds::new(point(px(x), px(y)), size(px(48.), px(30.)));
        let bar = size(px(132.), px(36.));
        let locate = |a, b| position(page, a, b, bar, px(6.));
        let top = line(302., 60.);
        let middle = line(440., 173.);
        let end = line(592., 278.);
        assert_eq!(locate(top, top), Some(point(px(306.), px(96.))));
        assert_eq!(locate(middle, end), Some(point(px(398.), px(131.))));
        assert_eq!(locate(end, end), Some(point(px(512.), px(236.))));
        assert_eq!(locate(top, end), None);
        assert_eq!(locate(line(320., 10.), line(481., 20.)), None);
        assert_eq!(locate(line(320., 310.), line(481., 340.)), None);
    }
}
