//! Read-only snapshot comparison reuses the same bounded manuscript layout.
use super::layout::{Frame, Page, Scroll};
use gpui_kit::{ScrollEvent, Window, canvas, component::ActiveTheme, div, prelude::*};
use lunita_application::Preferences;
use lunita_domain::{Document, Selection};

pub(crate) struct Preview {
    body: Document,
    prefs: Preferences,
    scroll: Scroll,
    title: String,
    label: String,
}
impl Preview {
    pub(crate) fn new(body: Document, mut prefs: Preferences, title: String, label: &str) -> Self {
        prefs.font_size = prefs.font_size.min(17);
        prefs.typewriter = false;
        Self {
            body,
            prefs,
            title,
            label: label.to_owned(),
            scroll: Scroll::default(),
        }
    }
}
impl Render for Preview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = Page {
            doc: self.body.clone(),
            selected: Selection::caret(0),
            marked: None,
            caption: self.label.clone(),
            title: self.title.clone(),
            prefs: self.prefs.clone(),
            scroll: self.scroll,
        };
        let owner = cx.entity();
        div()
            .id("preview")
            .size_full()
            .bg(cx.theme().background)
            .overflow_hidden()
            .on_scroll(cx.listener(|s, e: &ScrollEvent, w, cx| {
                s.scroll.delta += e.delta.pixel_delta(w.rem_size() * 1.8).y;
                cx.notify();
                cx.stop_propagation();
            }))
            .child(
                canvas(
                    move |bounds, w, cx| {
                        let frame = Frame::layout(&page, bounds, w, cx);
                        (page, frame)
                    },
                    move |_, (page, frame), w, cx| {
                        frame.paint(&page, false, w, cx);
                        owner.update(cx, |s, _| s.scroll = frame.scroll);
                    },
                )
                .size_full(),
            )
    }
}
