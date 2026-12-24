//! The active pane is always Studio.editor. The other document stays pinned
//! while hidden in planning or focus mode, with its own scroll and selection.
use super::{Studio, forms::Field, plan::Mode};
use crate::{
    editor::{Editor, Event},
    widgets::*,
};
use gpui_kit::{
    AnyElement, App, Entity, Focusable, FontWeight, Role, Subscription, Task, TestSupportExt as _,
    Window,
    component::{ActiveTheme, Selectable, Sizable, h_flex, v_flex},
    div,
    prelude::*,
    rems,
};

pub(super) struct Split {
    pub(super) other: Entity<Editor>,
    pub(super) other_load: Option<Task<()>>,
    pub(super) active_left: bool,
}

pub(super) fn pane_number(left: bool, active: bool, cx: &App) -> impl IntoElement {
    let t = cx.theme();
    h_flex()
        .flex_none()
        .size(rems(1.22))
        .justify_center()
        .rounded_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(tiny())
        .bg(if active { t.primary } else { t.muted })
        .text_color(if active {
            t.primary_foreground
        } else {
            t.muted_foreground
        })
        .child(if left { "1" } else { "2" })
}

impl Studio {
    pub(super) fn track_editor(
        editor: &Entity<Editor>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Subscription> {
        let source = editor.clone();
        let focus = cx.on_focus(&editor.focus_handle(cx), w, move |s, w, cx| {
            if s.editor != source {
                s.activate_other(w, cx);
            }
        });
        let events = cx.subscribe_in(editor, w, |s, source, event, w, cx| {
            if s.editor != *source && s.split.as_ref().is_none_or(|p| p.other != *source) {
                return;
            }
            let id = source.read(cx).id;
            match event {
                Event::Cross(landing) => s.cross(*landing, w, cx),
                Event::Visible(ids) => s.visible_scenes(ids, cx),
                Event::Word(word, remember) => s.word(word, *remember, w, cx),
                Event::Picture(path) => s.choose_picture(source, path.clone(), w, cx),
                Event::PasteUnavailable => {
                    s.notice = Some(
                        "No se pudo pegar el texto. Vuelve a copiarlo e inténtalo de nuevo.".into(),
                    );
                    cx.notify();
                }
                Event::Edited(delta) => {
                    s.pause_stale_review(cx);
                    if s.focus_mode && s.editor == *source {
                        s.controls_hidden = true;
                    }
                    if let Some(p) = &s.split {
                        let peer = if p.other == *source {
                            &s.editor
                        } else {
                            &p.other
                        };
                        peer.update(cx, |e, cx| e.follow_edit(id, *delta, cx));
                    }
                    s.changed(w, cx);
                }
                Event::Rename if !id.is_root() => s.prompt(Field::Rename(id), w, cx),
                _ => cx.notify(),
            }
        });
        vec![events, focus]
    }
    fn activate_other(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(split) = self.split.as_mut() else {
            return;
        };
        let old = self.editor.read(cx).id;
        let next = split.other.read(cx).id;
        self.book.update(cx, |b, _| b.pin(old, true));
        std::mem::swap(&mut self.editor, &mut split.other);
        split.active_left = !split.active_left;
        split.other_load = self.load_task.take();
        self.select(next, w, cx);
        if old != next {
            self.book.update(cx, |b, _| b.pin(next, false));
        }
        cx.notify();
    }
    pub(super) fn switch_pane(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.split.is_none() {
            return;
        }
        self.mode(Mode::Write, w, cx);
        self.activate_other(w, cx);
    }
    pub(super) fn stop_split(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(split) = self.split.take() else {
            return;
        };
        let inactive = split.other.read(cx).id;
        self.book.update(cx, |b, _| b.pin(inactive, false));
        self.editor.update(cx, |e, cx| {
            e.locked = false;
            cx.notify();
        });
        self._subscriptions = Self::track_editor(&self.editor, w, cx);
        self.plan.transition += 1;
        self.focus_content(w, cx);
        cx.notify();
    }
    pub(super) fn toggle_split(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.in_trash(cx) {
            return;
        }
        self.mode(Mode::Write, w, cx);
        if self.split.is_some() {
            self.stop_split(w, cx);
            return;
        }
        if self.book.read(cx).current().is_none() {
            self.split_on_load = !self.split_on_load;
            return;
        }
        self.stop_continuous(cx);
        let speller = std::sync::Arc::clone(&self.editor.read(cx).speller);
        let second = cx.new(|cx| Editor::new(self.book.clone(), speller, self.prefs.clone(), cx));
        second.update(cx, |e, cx| e.duplicate_view(self.editor.read(cx)));
        self._subscriptions
            .extend(Self::track_editor(&second, w, cx));
        self.split = Some(Split {
            other: second,
            other_load: None,
            active_left: true,
        });
        self.plan.transition += 1;
        self.activate_other(w, cx);
    }
    pub(super) fn manuscripts(&self, width: f32, tight: bool, cx: &Context<Self>) -> AnyElement {
        let Some(split) = self.split.as_ref().filter(|_| !self.focus_mode) else {
            return self.editor.clone().into_any_element();
        };
        let t = cx.theme();
        let pane = |left: bool| {
            let active = split.active_left == left;
            let editor = if active { &self.editor } else { &split.other };
            let locked = editor.read(cx).locked;
            let id = editor.read(cx).id;
            let title = self
                .book
                .read(cx)
                .project()
                .node(id)
                .map(|n| n.title.clone())
                .unwrap_or_default();
            let ink = if active {
                t.sidebar_accent_foreground
            } else {
                t.muted_foreground
            };
            v_flex()
                .id(if left { "first-pane" } else { "second-pane" })
                .min_w_0()
                .min_h_0()
                .flex_1()
                .child(
                    h_flex()
                        .h(rems(if tight { 1.85 } else { 2.4 }))
                        .px_2()
                        .flex_none()
                        .gap_1()
                        .border_b_1()
                        .when(active, |v| v.border_b_2())
                        .border_color(if active { t.primary } else { t.border })
                        .bg(if active { t.sidebar_accent } else { t.sidebar })
                        .child(
                            h_flex()
                                .id("pane-title")
                                .role(Role::Button)
                                .aria_label(format!("Panel {} · {title}", if left { 1 } else { 2 }))
                                .aria_selected(active)
                                .test_support()
                                .flex_1()
                                .h_full()
                                .min_w_0()
                                .pl_2()
                                .gap_2()
                                .text_color(ink)
                                .text_size(rems(0.82))
                                .when(active, |el| el.font_weight(FontWeight::SEMIBOLD))
                                .cursor_pointer()
                                .child(pane_number(left, active, cx))
                                .child(div().truncate().min_w_0().child(title))
                                .on_click(cx.listener(move |s, _, w, cx| {
                                    if active {
                                        s.focus_content(w, cx)
                                    } else {
                                        s.activate_other(w, cx)
                                    }
                                })),
                        )
                        .when(tight && active, |row| row.child(self.pane_format(cx)))
                        .child(
                            tool(
                                "lock",
                                if locked { "lock" } else { "lock-open" },
                                if locked {
                                    "Permitir edición"
                                } else {
                                    "Solo lectura en este panel"
                                },
                            )
                            .when(tight, |b| b.small())
                            .selected(locked)
                            .on_click(cx.listener(
                                move |s, _, w, cx| {
                                    if !active {
                                        s.activate_other(w, cx);
                                    }
                                    s.editor.update(cx, |e, cx| {
                                        e.locked = !e.locked;
                                        cx.notify();
                                    });
                                    s.focus_content(w, cx);
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            tool("close-pane", "x", "Cerrar este panel")
                                .when(tight, |b| b.small())
                                .on_click(cx.listener(move |s, _, w, cx| {
                                    if active {
                                        s.activate_other(w, cx);
                                    }
                                    s.stop_split(w, cx);
                                })),
                        ),
                )
                .child(div().flex_1().min_h_0().child(editor.clone()))
        };
        div()
            .size_full()
            .flex()
            .items_stretch()
            .when(width < 50., |r| r.flex_col())
            .child(pane(true))
            .child(
                div()
                    .flex_none()
                    .bg(t.border)
                    .when(width >= 50., |e| e.w_px())
                    .when(width < 50., |e| e.h_px()),
            )
            .child(pane(false))
            .into_any_element()
    }
}
