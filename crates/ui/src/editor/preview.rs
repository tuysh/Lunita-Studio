//! Read-only snapshot comparison reuses the same bounded manuscript layout.
use super::layout::{Frame, Highlights, Page, Scroll};
use crate::{
    theme,
    widgets::{content_size, icon, number, tiny, tool, word_label},
};
use gpui_kit::{
    AnyElement, Entity, FontWeight, Role, ScrollEvent, TestSupportExt as _, Window, canvas,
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
use std::{ops::Range, rc::Rc};

struct Preview {
    body: Document,
    prefs: Preferences,
    scroll: Scroll,
    ranges: Rc<[Range<usize>]>,
    active: usize,
    current: bool,
    has_marks: bool,
}
impl Preview {
    fn new(body: Document, current: bool, mut prefs: Preferences) -> Self {
        prefs.font_size = prefs.font_size.min(17);
        prefs.typewriter = false;
        Self {
            body,
            prefs,
            scroll: Scroll::default(),
            ranges: Rc::default(),
            active: 0,
            current,
            has_marks: false,
        }
    }
}
impl Render for Preview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = Page {
            read_only: true,
            doc: self.body.clone(),
            selected: Selection::caret(0),
            marked: None,
            caption: String::new(),
            title: String::new(),
            prefs: self.prefs.clone(),
            scroll: self.scroll,
        };
        let owner = cx.entity();
        let ranges = Rc::clone(&self.ranges);
        let active = self.active;
        let (tint, ink) = theme::revision(self.current, cx);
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
                        let highlights = Highlights {
                            ranges: &ranges,
                            active: Some(active),
                            tint,
                            ink,
                        };
                        frame.paint_with_highlights(&page, false, Some(highlights), w, cx);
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
    active: usize,
    changes: Option<usize>,
    grouped: bool,
    format_only: bool,
}

impl Comparison {
    pub(crate) fn new(
        current: Document,
        snapshot: Document,
        prefs: &Preferences,
        cx: &mut Context<Self>,
    ) -> Self {
        let versions = [
            cx.new(|_| Preview::new(current.clone(), true, prefs.clone())),
            cx.new(|_| Preview::new(snapshot.clone(), false, prefs.clone())),
        ];
        // Rope snapshots are cheap to share. Keep the window interactive while
        // comparing a long scene, and discard the result if its dialog closed.
        let job = cx.background_spawn(async move {
            let diff = current.changes_since(&snapshot);
            let format_only = diff.passages.is_empty() && current.spans() != snapshot.spans();
            (diff, format_only)
        });
        cx.spawn(async move |this, cx| {
            let (diff, format_only) = job.await;
            _ = this.update(cx, |s, cx| {
                s.grouped = diff.grouped;
                s.format_only = format_only;
                s.changes = Some(diff.passages.len());
                for pane in &s.versions {
                    pane.update(cx, |v, cx| {
                        v.ranges = diff
                            .passages
                            .iter()
                            .map(|change| {
                                if v.current {
                                    change.current.clone()
                                } else {
                                    change.snapshot.clone()
                                }
                            })
                            .collect();
                        v.has_marks = v.ranges.iter().any(|r| !r.is_empty());
                        cx.notify();
                    });
                }
                if !diff.passages.is_empty() {
                    s.jump(0, cx);
                }
                cx.notify();
            });
        })
        .detach();
        Self {
            versions,
            selected: 1,
            active: 0,
            changes: None,
            grouped: false,
            format_only: false,
        }
    }

    fn jump(&mut self, index: usize, cx: &mut Context<Self>) {
        self.active = index;
        for pane in &self.versions {
            pane.update(cx, |p, cx| {
                let range = &p.ranges[index];
                p.active = index;
                p.scroll = Scroll {
                    anchor: range.start,
                    seek: true,
                    ..Default::default()
                };
                cx.notify();
            });
        }
        // With a single tab visible, show the changed text, not an empty
        // insertion point. A replacement keeps the reader's chosen tab.
        if self.versions[self.selected].read(cx).ranges[index].is_empty() {
            self.selected = 1 - self.selected;
        }
        cx.notify();
    }

    fn navigation(&self, small: bool, cx: &Context<Self>) -> AnyElement {
        let count = self.changes.unwrap_or_default();
        if count == 0 {
            let message = match (self.changes, self.format_only) {
                (None, _) => "Comparando…",
                (_, true) => "Solo cambió el formato",
                _ => "Sin cambios",
            };
            return div()
                .id("comparison-state")
                .role(Role::Label)
                .aria_label(message)
                .test_support()
                .truncate()
                .px_2()
                .text_size(tiny())
                .text_color(cx.theme().muted_foreground)
                .child(message)
                .into_any_element();
        }
        let label = if self.grouped && count == 1 {
            "Por bloques".to_owned()
        } else if count == 1 {
            "1 cambio".to_owned()
        } else if small {
            format!("{}/{}", number(self.active + 1), number(count))
        } else if self.grouped {
            format!("Bloque {} de {}", number(self.active + 1), number(count))
        } else {
            format!("{} de {}", number(self.active + 1), number(count))
        };
        let description = if self.grouped {
            format!(
                "Ir al bloque {} de {} de esta revisión extensa",
                number(self.active + 1),
                number(count)
            )
        } else {
            format!(
                "Ir al cambio {} de {}",
                number(self.active + 1),
                number(count)
            )
        };
        let previous = (self.active + count - 1) % count;
        let next = (self.active + 1) % count;
        h_flex()
            .flex_none()
            .items_center()
            .when(count > 1, |row| {
                row.child(
                    tool("change-previous", "chevron-left", "Cambio anterior")
                        .small()
                        .on_click(cx.listener(move |s, _, _, cx| s.jump(previous, cx))),
                )
            })
            .child(
                Button::new("change-position")
                    .small()
                    .ghost()
                    .px_1()
                    .label(label)
                    .accessibility_label(description.clone())
                    .tooltip(description)
                    .on_click(cx.listener(|s, _, _, cx| s.jump(s.active, cx))),
            )
            .when(count > 1, |row| {
                row.child(
                    tool("change-next", "chevron-right", "Cambio siguiente")
                        .small()
                        .on_click(cx.listener(move |s, _, _, cx| s.jump(next, cx))),
                )
            })
            .into_any_element()
    }
}

impl Render for Comparison {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let space = content_size(w).width / w.rem_size();
        let narrow = space < 47.;
        let small = space < 32.;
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
            let (paper, ink) = theme::revision(i == 0, cx);
            let legend = if i == 0 { "+ Añadido" } else { "− Retirado" };
            if narrow {
                let selected = self.selected == i;
                header = header.child(
                    Button::new(("compare-tab", i))
                        .small()
                        .label(name)
                        .accessibility_label(label.clone())
                        .tooltip(label)
                        .role(Role::Tab)
                        .aria_selected(selected)
                        .when(selected, |v| v.primary())
                        .when(!selected, |v| v.ghost())
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.selected = i;
                            cx.notify();
                        })),
                );
            } else {
                if i == 1 {
                    header = header
                        .child(crate::widgets::rule(cx))
                        .child(self.navigation(false, cx))
                        .child(crate::widgets::rule(cx));
                }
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
                        .when(space >= 58. && self.versions[i].read(cx).has_marks, |row| {
                            row.child(
                                div()
                                    .id(("change-key", i))
                                    .role(Role::Label)
                                    .aria_label(legend)
                                    .test_support()
                                    .bg(paper)
                                    .text_color(ink)
                                    .rounded_md()
                                    .px_2()
                                    .py_0p5()
                                    .text_size(tiny())
                                    .child(legend),
                            )
                        })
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
            header = header
                .px_1()
                .child(div().flex_1())
                .child(self.navigation(true, cx))
                .when(!small, |row| {
                    row.child(div().flex_1()).child(
                        div()
                            .pr_2()
                            .min_w_0()
                            .truncate()
                            .text_size(tiny())
                            .text_color(t.muted_foreground)
                            .child(counts[self.selected].clone()),
                    )
                });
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
