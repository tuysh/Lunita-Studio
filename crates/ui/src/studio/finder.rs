//! One dialog owns its search options, original matches and replacement pass.
//! Only the current scene can be modified. Project results are navigation only.
mod view;
use super::{Studio, plan::Mode};
use crate::widgets::*;
use gpui_kit::{
    Entity, Focusable, ScrollStrategy, Subscription, Task, UniformListScrollHandle, WeakEntity,
    Window,
    component::{
        WindowExt,
        input::{Enter, InputEvent, InputState},
    },
    prelude::*,
};
use lunita_application::{Hit, Worker, Workspace};
use lunita_domain::{Id, Query, Replacement, Replacements, SearchOptions, Selection};
use std::{sync::Arc, time::Duration};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Scope {
    Project,
    Scene,
    Replace,
}

impl Scope {
    fn placeholder(self) -> &'static str {
        match self {
            Self::Project => "Buscar texto, títulos o notas…",
            Self::Scene | Self::Replace => "Buscar en esta escena…",
        }
    }
}

pub(super) struct Destination {
    id: Id,
    selection: Selection,
}

#[derive(Clone)]
struct Scene {
    id: Id,
    pass: Replacements,
    handled: usize,
}
enum Results {
    Project(Vec<Hit>),
    Scene(Scene),
}
struct Undo {
    before: Scene,
    index: usize,
    revision: u64,
}

struct Finder {
    studio: WeakEntity<Studio>,
    book: Entity<Workspace>,
    io: Worker,
    term: Entity<InputState>,
    replacement: Entity<InputState>,
    scope: Scope,
    options: SearchOptions,
    results: Results,
    active: usize,
    scroll: UniformListScrollHandle,
    task: Option<Task<()>>,
    waiting: bool,
    replacing: bool,
    issue: Option<String>,
    undo: Option<Undo>,
    _inputs: [Subscription; 2],
}

impl Finder {
    fn count(&self) -> usize {
        match &self.results {
            Results::Project(hits) => hits.len(),
            Results::Scene(scene) => scene.pass.visible(),
        }
    }
    fn hit(&self, index: usize) -> Option<Hit> {
        match &self.results {
            Results::Project(hits) => hits.get(index).cloned(),
            Results::Scene(scene) => Some(Hit::in_scene(
                scene.id,
                scene.pass.body(),
                scene.pass.range(index)?,
            )),
        }
    }
    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        self.active = if index < self.count() { index } else { 0 };
        self.scroll
            .scroll_to_item(self.active, ScrollStrategy::Nearest);
        cx.notify();
    }
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.active = 0;
        self.undo = None;
        self.results = Results::Project(vec![]);
        self.issue = None;
        self.task = None;
        self.replacing = false;
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        let value = self.term.read(cx).value();
        self.waiting = if self.scope == Scope::Project {
            !value.trim().is_empty()
        } else {
            !value.is_empty()
        };
        let book = self.book.read(cx);
        if !self.waiting {
            if self.scope == Scope::Project {
                let p = book.project();
                let hits = [Id::MANUSCRIPT, Id::RESEARCH]
                    .into_iter()
                    .flat_map(|id| p.subtree(id))
                    .filter(|id| !id.is_root())
                    .take(100)
                    .map(|id| Hit {
                        id,
                        offset: None,
                        length: 0,
                        highlight: None,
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
                self.results = Results::Project(hits);
            }
            cx.notify();
            return;
        }
        let id = book.selected();
        let scope = self.scope;
        let options = self.options;
        let io = self.io.clone();
        let body = book.current().map(|d| d.body().clone());
        let pending = (scope == Scope::Project && book.is_dirty()).then(|| book.pending());
        self.task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(120))
                .await;
            let result = async {
                let query = cx
                    .background_spawn(async move {
                        let term = if scope == Scope::Project {
                            value.trim()
                        } else {
                            value.as_ref()
                        };
                        Query::compile(term, options).map(Arc::new)
                    })
                    .await?;
                if scope == Scope::Project {
                    io.run(move |repo| repo.search_query(&query, pending.as_ref()))
                        .await
                        .map(Results::Project)
                        .map_err(|e| e.to_string())
                } else {
                    let text = if let Some(body) = body {
                        body
                    } else {
                        io.run(move |repo| repo.load(id))
                            .await
                            .map_err(|e| e.to_string())?
                    };
                    Ok(cx
                        .background_spawn(async move {
                            Results::Scene(Scene {
                                id,
                                pass: Replacements::new(text, query),
                                handled: 0,
                            })
                        })
                        .await)
                }
            }
            .await;
            _ = this.update(cx, |s, cx| {
                s.waiting = false;
                match result {
                    Ok(results) => s.results = results,
                    Err(e) => s.issue = Some(e),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn open(&self, w: &mut Window) -> bool {
        let Some(hit) = self.hit(self.active) else {
            return false;
        };
        let owner = self.studio.clone();
        let book = self.book.clone();
        w.on_next_frame(move |w, cx| {
            _ = owner.update(cx, |s, cx| {
                if s.book != book {
                    return;
                }
                s.open_passage(hit.id, hit.offset.map(|at| at..at + hit.length), w, cx);
            });
        });
        true
    }
}

impl Finder {
    fn locked(&self, cx: &Context<Self>) -> bool {
        self.studio
            .upgrade()
            .is_none_or(|owner| owner.read(cx).editor.read(cx).read_only(cx))
    }

    fn replace(&mut self, all: bool, w: &mut Window, cx: &mut Context<Self>) {
        if self.scope != Scope::Replace
            || self.replacing
            || self.count() == 0
            || self.issue.is_some()
            || self.locked(cx)
        {
            return;
        }
        let Results::Scene(scene) = &self.results else {
            return;
        };
        let mut next = scene.clone();
        let index = self.active;
        let text = self.replacement.read(cx).value();
        self.issue = None;
        if all {
            self.replacing = true;
            let amount = next.pass.remaining();
            let notes = self.book.read(cx).project().comments(next.id).cloned();
            self.task = Some(cx.spawn_in(w, async move |this, cx| {
                let (next, result) = cx
                    .background_spawn(async move {
                        let result = next.pass.replace_with_comments(&text, notes.as_ref());
                        (next, result)
                    })
                    .await;
                _ = this.update_in(cx, |s, w, cx| {
                    s.replacing = false;
                    match result {
                        Ok(edit) => s.commit(next, edit, amount, w, cx),
                        Err(e) => s.issue = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }));
            cx.notify();
        } else {
            match next.pass.replace_one(index, &text) {
                Ok(edit) => self.commit(next, edit, 1, w, cx),
                Err(e) => {
                    self.issue = Some(e.to_string());
                    cx.notify();
                }
            }
        }
    }

    fn commit(
        &mut self,
        mut next: Scene,
        edit: Replacement,
        amount: usize,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Results::Scene(before) = &self.results else {
            return;
        };
        let changed = edit.changed();
        let revision = self
            .studio
            .update(cx, |s, cx| {
                if s.book != self.book
                    || s.editor.read(cx).read_only(cx)
                    || s.closing
                    || s.going_home
                {
                    return None;
                }
                let id = next.id;
                if s.book.read(cx).selected() != id || s.editor.read(cx).id != id {
                    return None;
                }
                // A selection in Cards or Outline may only have its metadata
                // cached. Adopt exactly the body that generated this result.
                if s.book.read(cx).current().is_none() {
                    s.load_task = None;
                    s.deferred = None;
                    s.book.update(cx, |b, _| {
                        if let Ok(Some(request)) = b.select(id) {
                            b.loaded(request, before.pass.body().clone());
                        }
                    });
                    s.editor.update(cx, |e, cx| e.show(id, cx));
                }
                if !s
                    .editor
                    .update(cx, |e, cx| e.apply_replacement(edit, w, cx))
                {
                    return None;
                }
                if s.plan.mode != Mode::Write && !s.focus_mode {
                    s.plan.transition += 1;
                    s.plan.mode = Mode::Write;
                    s.atlas = None;
                    s.force_panel = false;
                }
                cx.notify();
                s.book.read(cx).current().map(|d| d.revision())
            })
            .ok()
            .flatten();
        let Some(revision) = revision else {
            self.refresh(cx);
            self.issue = Some("La escena cambió. Vuelve a revisar las coincidencias.".into());
            cx.notify();
            return;
        };
        if changed {
            self.undo = Some(Undo {
                before: before.clone(),
                index: self.active,
                revision,
            });
        }
        next.handled += amount;
        self.results = Results::Scene(next);
        // Removing the selected match shifts its successor into the same row.
        self.select(self.active, cx);
        self.replacement.update(cx, |f, cx| f.focus(w, cx));
    }

    fn undo(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.replacing {
            return;
        }
        let Some(undo) = self.undo.take() else {
            return;
        };
        let ok = self
            .studio
            .update(cx, |s, cx| {
                s.book == self.book
                    && s.editor.read(cx).id == undo.before.id
                    && s.editor
                        .update(cx, |e, cx| e.undo_replacement(undo.revision, w, cx))
            })
            .unwrap_or(false);
        if ok {
            self.issue = None;
            self.results = Results::Scene(undo.before);
            self.select(undo.index, cx);
            self.replacement.update(cx, |f, cx| f.focus(w, cx));
        } else {
            self.refresh(cx);
        }
    }

    fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let count = self.count();
        if count > 0 && !self.replacing {
            let delta = if forward { 1 } else { count - 1 };
            self.select((self.active + delta) % count, cx);
            cx.stop_propagation();
        }
    }

    fn enter(&mut self, e: &Enter, w: &mut Window, cx: &mut Context<Self>) {
        if self.scope == Scope::Replace {
            if e.secondary || self.replacement.focus_handle(cx).is_focused(w) {
                self.replace(false, w, cx);
            } else if !self.replacing {
                self.replacement.update(cx, |f, cx| f.focus(w, cx));
            }
            cx.stop_propagation();
        }
    }
}
impl Studio {
    pub(super) fn find(&self, scope: Scope, w: &mut Window, cx: &mut Context<Self>) {
        let b = self.book.read(cx);
        let scope = if super::trash::list_view(b) {
            Scope::Project
        } else if self.in_trash(cx) && scope == Scope::Replace {
            Scope::Scene
        } else {
            scope
        };
        let initial = b
            .current()
            .and_then(|d| {
                let range = d.selection().range();
                (range.len() <= 128).then(|| d.body().slice(range))
            })
            .unwrap_or_default();
        let term = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder(scope.placeholder())
                .default_value(initial)
        });
        let replacement = cx
            .new(|cx| InputState::new(w, cx).placeholder("Sustituir por… Deja vacío para borrar"));
        let book = self.book.clone();
        let studio = cx.weak_entity();
        let io = self.io.clone();
        let finder = cx.new(|cx: &mut Context<Finder>| {
            let input = cx.subscribe(&term, |s, _, e, cx| {
                if matches!(e, InputEvent::Change) {
                    s.refresh(cx)
                }
            });
            let correction = cx.subscribe(&replacement, |s, _, e, cx| {
                // A bad group reference belongs to the replacement field.
                // Keep any pattern or file errors until the search changes.
                if matches!(e, InputEvent::Change) && s.count() > 0 && s.issue.take().is_some() {
                    cx.notify();
                }
            });
            let mut this = Finder {
                studio,
                book,
                io,
                term: term.clone(),
                replacement,
                scope,
                options: SearchOptions::default(),
                results: Results::Project(vec![]),
                replacing: false,
                undo: None,
                active: 0,
                scroll: UniformListScrollHandle::new(),
                task: None,
                waiting: false,
                issue: None,
                _inputs: [input, correction],
            };
            this.refresh(cx);
            this
        });
        w.open_dialog(cx, move |d, w, cx| {
            let state = finder.read(cx);
            let confirm = finder.clone();
            let close = finder.clone();
            d.title(if state.scope == Scope::Replace {
                "Buscar y reemplazar"
            } else {
                "Buscar y abrir"
            })
            .centered()
            .w((w.rem_size() * 43.).min(content_size(w).width * 0.94))
            .child(finder.clone())
            .on_ok(move |_, w, cx| {
                confirm.update(cx, |s, _| s.scope != Scope::Replace && s.open(w))
            })
            .on_close(move |_, w, cx| {
                close.update(cx, |s, cx| {
                    s.task = None;
                    // A first edit from Cards or Outline replaces the view that
                    // owned focus before opening this dialog.
                    let studio = s.studio.clone();
                    w.defer(cx, move |w, cx| {
                        _ = studio.update(cx, |s, cx| s.focus_content(w, cx));
                    });
                })
            })
        });
        w.on_next_frame(move |w, cx| {
            term.update(cx, |f, cx| {
                f.focus(w, cx);
                f.select_all(w, cx);
            })
        });
    }
    pub(super) fn open_passage(
        &mut self,
        id: Id,
        range: Option<std::ops::Range<usize>>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select(id, w, cx);
        self.mode(Mode::Write, w, cx);
        if let Some(range) = range {
            self.jump = Some(Destination {
                id,
                selection: Selection {
                    anchor: range.start,
                    head: range.end,
                },
            });
            self.reveal_match(w, cx);
        }
        self.focus_content(w, cx);
    }
    pub(super) fn reveal_match(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.book.read(cx).current().is_some()
            && let Some(destination) = self.jump.take()
            && self.book.read(cx).selected() == destination.id
        {
            self.editor.update(cx, |e, cx| {
                e.select(destination.selection, w, cx);
            });
        }
    }
}
