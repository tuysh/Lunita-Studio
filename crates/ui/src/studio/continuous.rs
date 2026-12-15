//! Only the documents near the viewport can be pinned in continuous mode.
//! The editor requests them by ID and never sees the repository.
use super::{Mode, Studio};
use crate::editor::Landing;
use gpui_kit::{Context, Task, Window};
use lunita_domain::Id;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Continuous {
    pinned: BTreeSet<Id>,
    loading: BTreeMap<Id, Task<()>>,
}

impl Studio {
    pub(super) fn toggle_continuous(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.in_trash(cx) {
            return;
        }
        self.split_on_load = false;
        if !self.focus_mode {
            self.mode(Mode::Write, w, cx);
        }
        if self.continuous.is_some() {
            self.stop_continuous(cx);
        } else {
            self.stop_split(w, cx);
            self.continuous = Some(Continuous::default());
            self.editor.update(cx, |e, cx| e.continuous(true, cx));
        }
        self.focus_content(w, cx);
        cx.notify();
    }

    pub(super) fn stop_continuous(&mut self, cx: &mut Context<Self>) {
        if let Some(stream) = self.continuous.take() {
            self.book.update(cx, |book, _| {
                for id in stream.pinned {
                    book.pin(id, false);
                }
            });
            self.editor.update(cx, |e, cx| e.continuous(false, cx));
        }
    }

    pub(super) fn cross(&mut self, to: Landing, w: &mut Window, cx: &mut Context<Self>) {
        let Some(stream) = self.continuous.as_mut() else {
            return;
        };
        if self.book.read(cx).project().node(to.id).is_none() {
            return;
        }
        // Keep both sides available until the newly anchored viewport is measured.
        let old = self.book.read(cx).selected();
        stream.pinned.insert(old);
        self.book.update(cx, |b, _| b.pin(old, true));
        stream.loading.remove(&to.id);
        self.select(to.id, w, cx);
        self.editor.update(cx, |e, cx| e.land(to, w, cx));
    }

    pub(super) fn visible_scenes(&mut self, ids: &[Id], cx: &mut Context<Self>) {
        let Some(stream) = self.continuous.as_mut() else {
            return;
        };
        let next = ids.iter().copied().collect::<BTreeSet<_>>();
        stream.loading.retain(|id, _| next.contains(id));
        self.book.update(cx, |book, _| {
            for &id in next.difference(&stream.pinned) {
                book.pin(id, true);
            }
            for &id in stream.pinned.difference(&next) {
                book.pin(id, false);
            }
        });
        stream.pinned = next;
        for &id in ids {
            if self.book.read(cx).draft(id).is_some() || stream.loading.contains_key(&id) {
                continue;
            }
            let io = self.io.clone();
            let book = self.book.clone();
            let task = cx.spawn(async move |this, cx| {
                let result = io.run(move |repo| repo.load(id)).await;
                _ = this.update(cx, |s, cx| {
                    if book != s.book {
                        return;
                    }
                    let Some(active) = &mut s.continuous else {
                        return;
                    };
                    if !active.pinned.contains(&id) {
                        return;
                    }
                    active.loading.remove(&id);
                    match result {
                        Ok(body) => {
                            book.update(cx, |b, _| b.load_pinned(id, body));
                            s.editor.update(cx, |_, cx| cx.notify());
                        }
                        Err(error) => s.notice = Some(error.to_string()),
                    }
                    cx.notify();
                });
            });
            stream.loading.insert(id, task);
        }
    }
}
