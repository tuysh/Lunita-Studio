//! Read-only snapshot comparison reuses the same bounded manuscript layout.
use super::layout::{Frame, Page, Scroll};
use crate::widgets::{content_size, icon, tiny, word_label};
use gpui_kit::{
    Entity, FontWeight, Role, ScrollEvent, TestSupportExt as _, Window, canvas,
    component::{
        ActiveTheme, Sizable,
        button::{Button, ButtonVariants},
        h_flex, v_flex,
    },
    div,
    prelude::*,
    rems,
};
use lunita_application::Preferences;
use lunita_domain::{Document, Selection};

struct Preview {
    body: Document,
    prefs: Preferences,
    scroll: Scroll,
}
impl Preview {
    fn new(body: Document, mut prefs: Preferences) -> Self {
        prefs.font_size = prefs.font_size.min(17);
        prefs.typewriter = false;
        Self {
            body,
            prefs,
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
            caption: String::new(),
            title: String::new(),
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

/// Both versions keep their scroll position when a narrow window switches
/// between tabs or is resized back to a side-by-side layout.
pub(crate) struct Comparison {
    versions: [Entity<Preview>; 2],
    selected: usize,
}

impl Comparison {
    pub(crate) fn new(
        current: Document,
        snapshot: Document,
        prefs: &Preferences,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            versions: [current, snapshot].map(|body| cx.new(|_| Preview::new(body, prefs.clone()))),
            selected: 1,
        }
    }
}

impl Render for Comparison {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let narrow = content_size(w).width / w.rem_size() < 47.;
        let t = cx.theme();
        let names = ["Actual", "Instantánea"];
        let counts = self
            .versions
            .each_ref()
            .map(|v| word_label(v.read(cx).body.words()));
        let mut header = h_flex()
            .w_full()
            .flex_none()
            .h(rems(2.2))
            .gap_1()
            .bg(t.sidebar);
        let mut body = h_flex().w_full().flex_1().min_h_0().gap_px();
        for (i, name) in names.into_iter().enumerate() {
            let label = format!("{name} · {}", counts[i]);
            if narrow {
                let selected = self.selected == i;
                header = header.child(
                    Button::new(("compare-tab", i))
                        .small()
                        .label(name)
                        .accessibility_label(label.clone())
                        .tooltip(label)
                        .when(selected, |v| v.primary())
                        .when(!selected, |v| v.ghost())
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.selected = i;
                            cx.notify();
                        })),
                );
            } else {
                header = header.child(
                    h_flex()
                        .id(("compare-label", i))
                        .role(Role::Label)
                        .aria_label(label)
                        .test_support()
                        .px_4()
                        .flex_1()
                        .gap_2()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .child(icon(if i == 0 { "pencil" } else { "clock" }).text_color(t.primary))
                        .child(name)
                        .child(div().flex_1())
                        .child(
                            div()
                                .text_size(tiny())
                                .text_color(t.muted_foreground)
                                .child(counts[i].clone()),
                        ),
                );
            }
            if !narrow || self.selected == i {
                body = body.child(
                    div()
                        .h_full()
                        .flex_1()
                        .min_w_0()
                        .pt_1()
                        .bg(t.background)
                        .child(self.versions[i].clone()),
                );
            }
        }
        if narrow {
            header = header.px_1().child(div().flex_1()).child(
                div()
                    .pr_2()
                    .min_w_0()
                    .truncate()
                    .text_size(tiny())
                    .text_color(t.muted_foreground)
                    .child(counts[self.selected].clone()),
            );
        }
        v_flex()
            .size_full()
            .border_1()
            .border_color(t.border)
            .rounded_md()
            .overflow_hidden()
            .gap_px()
            .bg(t.border)
            .child(header)
            .child(body)
    }
}
