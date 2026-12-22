//! Comments belong to a passage, separate from the inspector's document notes.
//! The browser works from metadata, including for scenes that aren't loaded.
mod inline;
mod view;
use super::{Mode, Studio};
use crate::{theme, widgets::*};
use gpui_kit::{
    AnyElement, App, Entity, Focusable, FontWeight, KeyDownEvent, Role, Subscription,
    TestSupportExt as _, UniformListScrollHandle, WeakEntity, Window,
    component::{
        ActiveTheme, Selectable, Sizable, WindowExt,
        button::{Button, ButtonVariants},
        h_flex,
        input::{Enter, Input, InputEvent, InputState, Textarea, TextareaState},
        v_flex,
    },
    div,
    prelude::*,
    rems, uniform_list,
};
use lunita_application::{Failure, Result, Workspace};
use lunita_domain::{Comment, Id, Project};
use std::ops::Range;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Key(Id, u64);
impl Key {
    fn note(self, p: &Project) -> Option<&Comment> {
        p.comments(self.0)?.get(self.1)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    List,
    Write(Option<Key>),
    Delete(Key),
}

struct Passage {
    range: Range<usize>,
    revision: u64,
    quote: String,
}
struct Margin {
    owner: WeakEntity<Studio>,
    book: Entity<Workspace>,
    scene: Id,
    passage: Option<Passage>,
    caret: Option<Range<usize>>,
    filter: Entity<InputState>,
    scroll: UniformListScrollHandle,
    _search: Subscription,
    input: Entity<TextareaState>,
    screen: Screen,
    project: bool,
    resolved: bool,
    error: Option<String>,
    direct: bool,
    shortcut: String,
}

impl Studio {
    pub(super) fn comments(&self, new: bool, w: &mut Window, cx: &mut Context<Self>) {
        self.comment_dialog(
            if new {
                Screen::Write(None)
            } else {
                Screen::List
            },
            w,
            cx,
        )
    }

    fn comment_dialog(&self, requested: Screen, w: &mut Window, cx: &mut Context<Self>) {
        if self.closing || self.files.active {
            return;
        }
        let editor = self.editor.read(cx);
        let book = self.book.read(cx);
        let scene = book.selected();
        let range = editor.position().range();
        let trash = book.project().in_trash(scene);
        let caret =
            (self.plan.mode == Mode::Write && editor.id == scene && book.current().is_some())
                .then(|| range.clone());
        let passage = book
            .current()
            .filter(|d| {
                self.plan.mode == Mode::Write
                    && !editor.read_only(cx)
                    && editor.id == scene
                    && !range.is_empty()
                    && range.end <= d.body().len()
            })
            .map(|d| Passage {
                quote: d
                    .body()
                    .slice(range.start..range.end.min(range.start + 180)),
                range,
                revision: d.revision(),
            })
            .filter(|p| !p.quote.trim().is_empty());
        let screen = match requested {
            Screen::Write(None) if passage.is_none() => Screen::List,
            other => other,
        };
        let direct = screen != Screen::List;
        let initial = match screen {
            Screen::Write(Some(key)) => key
                .note(book.project())
                .map_or("", Comment::note)
                .to_owned(),
            _ => String::new(),
        };
        let owner = cx.weak_entity();
        let panel = cx.new(|cx: &mut Context<Margin>| {
            let filter = cx.new(|cx| {
                InputState::new(w, cx).placeholder("Buscar en comentarios, citas y títulos…")
            });
            let listener = cx.subscribe(&filter, |s, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    s.reset_list(cx);
                }
            });
            Margin {
                owner,
                book: self.book.clone(),
                scene,
                caret,
                filter,
                scroll: UniformListScrollHandle::new(),
                _search: listener,
                passage,
                input: Margin::input(&initial, w, cx),
                screen,
                project: trash,
                resolved: !trash && requested == Screen::List && self.inspector.resolved,
                error: None,
                direct,
                shortcut: self.tip(super::NewComment),
            }
        });
        let focus = panel.read(cx).input.clone();
        w.open_dialog(cx, move |d, w, cx| {
            let screen = panel.read(cx).screen;
            d.title(match screen {
                Screen::List => "Comentarios",
                Screen::Write(None) => "Nuevo comentario",
                Screen::Write(Some(_)) => "Editar comentario",
                Screen::Delete(_) => "Eliminar comentario",
            })
            .centered()
            .overlay_closable(false)
            .w(
                (w.rem_size() * if screen == Screen::List { 43. } else { 34. })
                    .min(w.viewport_size().width * 0.94),
            )
            .child(panel.clone())
            .on_ok(|_, _, _| false)
        });
        if matches!(screen, Screen::Write(_)) {
            w.on_next_frame(move |w, cx| focus.update(cx, |f, cx| f.focus(w, cx)));
        }
    }
    fn change_comment(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Workspace) -> Result<()>,
    ) -> Result<()> {
        if self.closing || self.files.active {
            return Err(Failure::Message(
                "Espera a que termine la operación actual.".into(),
            ));
        }
        self.book.update(cx, |b, _| change(b))?;
        self.editor.update(cx, |_, cx| cx.notify());
        if let Some(split) = &self.split {
            split.other.update(cx, |_, cx| cx.notify());
        }
        self.changed(w, cx);
        cx.notify();
        Ok(())
    }
}
impl Margin {
    fn input(text: &str, w: &mut Window, cx: &mut App) -> Entity<TextareaState> {
        cx.new(|cx| {
            TextareaState::new(w, cx)
                .rows(4)
                .placeholder("¿Qué quieres recordar al revisar?")
                .default_value(text.to_owned())
        })
    }

    fn show(&mut self, screen: Screen, w: &mut Window, cx: &mut Context<Self>) {
        self.screen = screen;
        self.error = None;
        if let Screen::Write(key) = screen {
            let text = key
                .and_then(|k| k.note(self.book.read(cx).project()))
                .map_or("", Comment::note)
                .to_owned();
            self.input = Self::input(&text, w, cx);
            let focus = self.input.clone();
            w.on_next_frame(move |w, cx| focus.update(cx, |f, cx| f.focus(w, cx)));
        }
        w.refresh();
        cx.notify();
    }

    fn back(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.direct {
            w.close_dialog(cx);
        } else {
            self.show(Screen::List, w, cx);
        }
    }

    fn apply(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Workspace) -> Result<()>,
    ) -> bool {
        let result = self
            .owner
            .update(cx, |s, cx| {
                if s.book != self.book {
                    return Err(Failure::Disconnected);
                }
                s.change_comment(w, cx, change)?;
                if self.screen == Screen::Write(None) {
                    s.inspector.resolved = false;
                    s.inspector.comments_open = true;
                }
                Ok(())
            })
            .unwrap_or(Err(Failure::Disconnected));
        self.error = result.err().map(|e| e.to_string());
        cx.notify();
        self.error.is_none()
    }

    fn link(
        &mut self,
        key: Option<Key>,
        text: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(p) = self.passage.as_ref() else {
            return false;
        };
        let id = self.scene;
        let revision = p.revision;
        let range = p.range.clone();
        self.apply(w, cx, |b| {
            if b.selected() != id
                || b.draft(id).is_none_or(|d| d.revision() != revision)
                || key.is_some_and(|k| k.0 != id)
            {
                return Err(Failure::Message(
                    "El fragmento ha cambiado. Vuelve a seleccionarlo.".into(),
                ));
            }
            if let Some(Key(_, key)) = key {
                b.attach_comment(id, key, range)?;
            } else {
                b.comment(id, range, text)?;
            }
            Ok(())
        })
    }

    fn commit(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let text = self.input.read(cx).value().to_string();
        let saved = match self.screen {
            Screen::List => false,
            Screen::Write(None) => self.link(None, &text, w, cx),
            Screen::Write(Some(Key(id, key))) => {
                self.apply(w, cx, |b| b.edit_comment(id, key, &text))
            }
            Screen::Delete(Key(id, key)) => self.apply(w, cx, |b| b.remove_comment(id, key)),
        };
        if saved {
            if self.screen == Screen::Write(None) {
                self.resolved = false;
            }
            self.back(w, cx);
        }
    }

    fn visit(&self, key: Key, w: &mut Window, cx: &mut Context<Self>) {
        let owner = self.owner.clone();
        let book = self.book.clone();
        w.close_dialog(cx);
        w.on_next_frame(move |w, cx| {
            _ = owner.update(cx, |s, cx| {
                if s.book != book || s.closing || s.files.active {
                    return;
                }
                let p = book.read(cx).project();
                if p.in_trash(key.0) {
                    return;
                }
                if let Some(note) = key.note(p) {
                    let range = note.range();
                    s.open_passage(key.0, range, w, cx);
                }
            });
        });
    }

    fn reset_list(&mut self, cx: &mut Context<Self>) {
        self.scroll = UniformListScrollHandle::new();
        cx.notify();
    }
    fn at_cursor(&self, id: Id, note: &Comment) -> bool {
        id == self.scene && at_cursor(self.caret.as_ref(), note)
    }
    fn entries(&self, p: &Project, filter: &str) -> (Vec<Key>, [usize; 2]) {
        let ids = if self.project {
            let mut ids = p.subtree(Id::MANUSCRIPT);
            ids.extend(p.subtree(Id::RESEARCH));
            ids
        } else if !p.in_trash(self.scene) {
            vec![self.scene]
        } else {
            vec![]
        };
        let mut rows = Vec::new();
        let mut counts = [0, 0];
        for id in ids {
            if let Some(notes) = p.comments(id) {
                let start = rows.len();
                let in_title = filter.is_empty()
                    || p.node(id)
                        .is_some_and(|n| search_key(&n.title).contains(filter));
                for n in notes.all() {
                    if !in_title
                        && !search_key(n.note()).contains(filter)
                        && !search_key(n.excerpt()).contains(filter)
                    {
                        continue;
                    }
                    counts[usize::from(n.resolved())] += 1;
                    if n.resolved() == self.resolved {
                        rows.push(Key(id, n.id()));
                    }
                }
                rows[start..].sort_by_key(|k| {
                    let note = k.note(p);
                    let here = !self.project && note.is_some_and(|n| self.at_cursor(id, n));
                    (
                        !here,
                        note.and_then(Comment::range)
                            .map_or(usize::MAX, |r| r.start),
                    )
                });
            }
        }
        (rows, counts)
    }
}

fn at_cursor(caret: Option<&Range<usize>>, note: &Comment) -> bool {
    caret.is_some_and(|cursor| {
        note.range().is_some_and(|r| {
            if cursor.is_empty() {
                r.contains(&cursor.start)
            } else {
                r.start < cursor.end && r.end > cursor.start
            }
        })
    })
}
