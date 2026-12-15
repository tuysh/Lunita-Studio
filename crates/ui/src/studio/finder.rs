//! Keyboard-first document switcher and in-scene search. Every query owns
//! a cancellable task. Only the selected item ever enters the editor.
use super::{Studio, plan::Mode};
use crate::widgets::*;
use gpui_kit::{
    Entity, FontWeight, HighlightStyle, KeyDownEvent, Role, ScrollStrategy, StyledText,
    Subscription, Task, UniformListScrollHandle, WeakEntity, Window,
    component::{
        ActiveTheme, Disableable, Selectable, WindowExt,
        button::{Button, ButtonVariants},
        h_flex,
        input::{Input, InputEvent, InputState},
        v_flex,
    },
    div,
    prelude::*,
    uniform_list,
};
use lunita_application::{Hit, Worker, Workspace};
use lunita_domain::{Document, Id, Pattern, Selection};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Scope {
    Project,
    Scene,
    Replace,
}

pub(super) struct Destination {
    id: Id,
    selection: Selection,
    replacement: Option<String>,
}

struct Finder {
    studio: WeakEntity<Studio>,
    book: Entity<Workspace>,
    io: Worker,
    term: Entity<InputState>,
    replacement: Entity<InputState>,
    scope: Scope,
    hits: Vec<Hit>,
    active: usize,
    scroll: UniformListScrollHandle,
    task: Option<Task<()>>,
    waiting: bool,
    issue: Option<String>,
    _input: Subscription,
}

fn in_scene(id: Id, text: Document, term: &str) -> Vec<Hit> {
    let pattern = Pattern::new(term);
    text.matches(&pattern)
        .take(500)
        .map(|area| {
            let from = area.start.saturating_sub(36);
            let mut preview = text
                .slice(from..(area.end + 60).min(text.len()).min(from + 120))
                .replace('\n', " ");
            if from > 0 {
                preview.insert(0, '…');
            }
            Hit {
                id,
                preview,
                offset: Some(area.start),
                length: area.len(),
            }
        })
        .collect()
}

impl Finder {
    fn switch(&mut self, scope: Scope, cx: &mut Context<Self>) {
        self.scope = scope;
        self.refresh(cx);
    }
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.active = 0;
        self.hits.clear();
        self.issue = None;
        self.task = None;
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        let value = self.term.read(cx).value();
        self.waiting = !value.trim().is_empty();
        let book = self.book.read(cx);
        if !self.waiting {
            if self.scope == Scope::Project {
                let p = book.project();
                self.hits = [Id::MANUSCRIPT, Id::RESEARCH]
                    .into_iter()
                    .flat_map(|id| p.subtree(id))
                    .filter(|id| !id.is_root())
                    .take(100)
                    .map(|id| Hit {
                        id,
                        offset: None,
                        length: 0,
                        preview: p
                            .node(id)
                            .unwrap()
                            .details
                            .synopsis
                            .chars()
                            .take(100)
                            .collect(),
                    })
                    .collect();
            }
            cx.notify();
            return;
        }
        let id = book.selected();
        let scope = self.scope;
        let io = self.io.clone();
        let body = book.current().map(|d| d.body().clone());
        let pending = (scope == Scope::Project && book.is_dirty()).then(|| book.pending());
        self.task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(120))
                .await;
            let result = if scope == Scope::Project {
                io.run(move |repo| repo.search_with(&value, pending.as_ref()))
                    .await
            } else if let Some(text) = body {
                Ok(cx
                    .background_spawn(async move { in_scene(id, text, &value) })
                    .await)
            } else {
                // A planning selection may only have its metadata in memory.
                io.run(move |repo| repo.load(id).map(|text| in_scene(id, text, &value)))
                    .await
            };
            _ = this.update(cx, |s, cx| {
                s.waiting = false;
                match result {
                    Ok(hits) => s.hits = hits,
                    Err(e) => s.issue = Some(e.to_string()),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }
    fn apply(&self, replace: bool, w: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(hit) = self.hits.get(self.active).cloned() else {
            return false;
        };
        let replacement = (replace && self.scope == Scope::Replace)
            .then(|| self.replacement.read(cx).value().to_string());
        let owner = self.studio.clone();
        let book = self.book.clone();
        w.on_next_frame(move |w, cx| {
            _ = owner.update(cx, |s, cx| {
                if s.book != book {
                    return;
                }
                s.select(hit.id, w, cx);
                s.mode(Mode::Write, w, cx);
                if let Some(at) = hit.offset {
                    s.jump = Some(Destination {
                        id: hit.id,
                        selection: Selection {
                            anchor: at,
                            head: at + hit.length,
                        },
                        replacement,
                    });
                    s.reveal_match(w, cx);
                }
                s.focus_content(w, cx);
            });
        });
        true
    }
    fn keys(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        if k.modifiers.alt || k.modifiers.platform {
            return;
        }
        match k.key.as_str() {
            "up" => self.active = self.active.saturating_sub(1),
            "down" => self.active = (self.active + 1).min(self.hits.len().saturating_sub(1)),
            "enter" if k.modifiers.control && self.scope == Scope::Replace => {
                if self.apply(true, w, cx) {
                    w.close_dialog(cx);
                }
            }
            _ => return,
        }
        self.scroll
            .scroll_to_item(self.active, ScrollStrategy::Nearest);
        cx.stop_propagation();
        cx.notify();
    }
}

impl Render for Finder {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let owner = cx.entity();
        let t = cx.theme();
        let mut scopes = h_flex().gap_1();
        for (scope, label) in [
            (Scope::Project, "Proyecto"),
            (Scope::Scene, "Escena"),
            (Scope::Replace, "Reemplazar"),
        ] {
            scopes = scopes.child(
                Button::new(label)
                    .ghost()
                    .selected(self.scope == scope)
                    .label(label)
                    .on_click(cx.listener(move |s, _, w, cx| {
                        s.switch(scope, cx);
                        s.term.update(cx, |f, cx| f.focus(w, cx));
                    })),
            );
        }
        let empty = self.issue.clone().unwrap_or_else(|| {
            if self.waiting {
                "Buscando…".into()
            } else if self.term.read(cx).value().is_empty() {
                "Escribe una palabra o una frase.".into()
            } else {
                "Sin coincidencias".into()
            }
        });
        let count = self.hits.len();
        let status = if count == 0 {
            String::new()
        } else {
            let limit = if self.scope == Scope::Project {
                100
            } else {
                500
            };
            format!(
                "{} / {count}{}",
                self.active + 1,
                if count == limit { "+" } else { "" }
            )
        };
        v_flex()
            .w_full()
            .gap_2()
            .capture_key_down(cx.listener(Self::keys))
            .child(scopes)
            .child(
                Input::new(&self.term)
                    .prefix(icon("search"))
                    .aria_label("Buscar")
                    .cleanable(true),
            )
            .when(self.scope == Scope::Replace, |v| {
                v.child(
                    h_flex()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(Input::new(&self.replacement).aria_label("Sustituir por")),
                        )
                        .child(
                            Button::new("replace")
                                .primary()
                                .label("Reemplazar")
                                .tooltip("Reemplazar · Ctrl+Intro")
                                .disabled(count == 0)
                                .on_click(cx.listener(|s, _, w, cx| {
                                    if s.apply(true, w, cx) {
                                        w.close_dialog(cx)
                                    }
                                })),
                        ),
                )
            })
            .when(count == 0, |v| {
                v.child(
                    div()
                        .p_4()
                        .text_sm()
                        .text_color(t.muted_foreground)
                        .child(empty),
                )
            })
            .when(count > 0, |v| {
                v.child(
                    uniform_list("results", count, move |range, _, cx| {
                        let s = owner.read(cx);
                        let book = s.book.read(cx);
                        let pattern = Pattern::new(s.term.read(cx).value().trim());
                        range
                            .filter_map(|ix| {
                                let hit = s.hits.get(ix)?;
                                let node = book.project().node(hit.id)?;
                                let weak = owner.downgrade();
                                let active = ix == s.active;
                                let t = cx.theme();
                                let excerpt = if hit.preview.trim().is_empty() {
                                    format!(
                                        "{} · {} palabras",
                                        node.details.status.label(),
                                        number(node.words)
                                    )
                                } else {
                                    hit.preview.clone()
                                };
                                let mut positions: Vec<_> =
                                    excerpt.char_indices().map(|(index, _)| index).collect();
                                positions.push(excerpt.len());
                                let mark = HighlightStyle {
                                    color: Some(t.foreground),
                                    background_color: Some(crate::theme::marker(cx)),
                                    font_weight: Some(FontWeight::SEMIBOLD),
                                    ..Default::default()
                                };
                                let highlights = pattern
                                    .ranges(excerpt.chars())
                                    .map(|r| (positions[r.start]..positions[r.end], mark));
                                let excerpt =
                                    StyledText::new(excerpt.clone()).with_highlights(highlights);
                                Some(
                                    h_flex()
                                        .id(("result", ix))
                                        .w_full()
                                        .h_16()
                                        .px_3()
                                        .gap_3()
                                        .role(Role::ListBoxOption)
                                        .aria_selected(active)
                                        .aria_label(node.title.clone())
                                        .cursor_pointer()
                                        .rounded_md()
                                        .when(active, |e| e.bg(t.sidebar_accent))
                                        .when(!active, |e| e.hover(|e| e.bg(t.list_hover)))
                                        .child(
                                            icon(if node.is_folder() {
                                                "folder"
                                            } else {
                                                "file-text"
                                            })
                                            .text_color(t.muted_foreground),
                                        )
                                        .child(
                                            v_flex()
                                                .flex_1()
                                                .min_w_0()
                                                .gap_1()
                                                .child(
                                                    div()
                                                        .truncate()
                                                        .text_sm()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .child(node.title.clone()),
                                                )
                                                .child(
                                                    div()
                                                        .truncate()
                                                        .text_size(tiny())
                                                        .text_color(if active {
                                                            t.sidebar_accent_foreground
                                                        } else {
                                                            t.muted_foreground
                                                        })
                                                        .child(excerpt),
                                                ),
                                        )
                                        .when(active, |e| {
                                            e.child(icon("corner-down-left").text_color(t.primary))
                                        })
                                        .on_click(move |_, w, cx| {
                                            _ = weak.update(cx, |s, cx| {
                                                s.active = ix;
                                                if s.apply(false, w, cx) {
                                                    w.close_dialog(cx);
                                                }
                                            });
                                        }),
                                )
                            })
                            .collect::<Vec<_>>()
                    })
                    .track_scroll(&self.scroll)
                    .w_full()
                    .h((w.viewport_size().height * 0.4)
                        .min(w.rem_size() * (count.min(6) * 4) as f32)),
                )
            })
            .child(
                h_flex()
                    .justify_between()
                    .text_size(tiny())
                    .text_color(t.muted_foreground)
                    .child("↑ ↓  Seleccionar     Intro  Abrir     Esc  Cerrar")
                    .child(status),
            )
    }
}

impl Studio {
    pub(super) fn find(&self, scope: Scope, w: &mut Window, cx: &mut Context<Self>) {
        let b = self.book.read(cx);
        let initial = b
            .current()
            .and_then(|d| {
                let range = d.selection().range();
                (range.len() <= 128).then(|| d.body().slice(range))
            })
            .unwrap_or_default();
        let term = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder("Buscar texto, títulos o notas…")
                .default_value(initial)
        });
        let replacement = cx.new(|cx| InputState::new(w, cx).placeholder("Sustituir por…"));
        let book = self.book.clone();
        let studio = cx.weak_entity();
        let io = self.io.clone();
        let finder = cx.new(|cx: &mut Context<Finder>| {
            let input = cx.subscribe(&term, |s, _, e, cx| {
                if matches!(e, InputEvent::Change) {
                    s.refresh(cx)
                }
            });
            let mut this = Finder {
                studio,
                book,
                io,
                term: term.clone(),
                replacement,
                scope,
                hits: vec![],
                active: 0,
                scroll: UniformListScrollHandle::new(),
                task: None,
                waiting: false,
                issue: None,
                _input: input,
            };
            this.refresh(cx);
            this
        });
        w.open_dialog(cx, move |d, w, _| {
            let finder = finder.clone();
            d.title("Buscar y abrir")
                .centered()
                .w((w.rem_size() * 38.).min(w.viewport_size().width * 0.94))
                .child(finder.clone())
                .on_ok(move |_, w, cx| finder.update(cx, |s, cx| s.apply(false, w, cx)))
        });
        w.on_next_frame(move |w, cx| {
            term.update(cx, |f, cx| {
                f.focus(w, cx);
                f.select_all(w, cx);
            })
        });
    }
    pub(super) fn reveal_match(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.book.read(cx).current().is_some()
            && let Some(destination) = self.jump.take()
            && self.book.read(cx).selected() == destination.id
        {
            self.editor.update(cx, |e, cx| {
                e.select(destination.selection, w, cx);
                if let Some(text) = destination.replacement {
                    e.insert(&text, w, cx);
                }
            });
        }
    }
}
