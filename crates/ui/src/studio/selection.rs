//! Show the active pane's selection without flattening the document or
//! recounting the same selection on every frame.
use super::{Studio, plan::Mode};
use crate::widgets::number;
use gpui_kit::{Task, prelude::*};
use lunita_domain::Id;
use std::{ops::Range, time::Duration};

#[derive(Clone, PartialEq)]
struct Key {
    scene: Id,
    revision: u64,
    range: Range<usize>,
}

pub(super) struct SelectionStats {
    key: Key,
    words: Option<usize>,
    _count: Option<Task<()>>,
}

pub(super) fn word_label(count: usize) -> String {
    if count == 1 {
        "1 palabra".into()
    } else {
        format!("{} palabras", number(count))
    }
}

pub(super) fn character_label(count: usize) -> String {
    if count == 1 {
        "1 carácter".into()
    } else {
        format!("{} caracteres", number(count))
    }
}

impl SelectionStats {
    pub(super) fn label(&self, total: usize, wide: bool) -> String {
        let Some(words) = self.words else {
            return character_label(self.key.range.len());
        };
        if wide && total > 1 {
            format!(
                "{} de {} · {}",
                number(words),
                word_label(total),
                character_label(self.key.range.len())
            )
        } else if wide {
            format!(
                "{} · {}",
                word_label(words),
                character_label(self.key.range.len())
            )
        } else {
            word_label(words)
        }
    }
}

impl Studio {
    pub(super) fn selection_stats(&mut self, cx: &mut Context<Self>) {
        let position = self.editor.read(cx).position();
        if position.is_empty() || self.focus_mode || self.plan.mode != Mode::Write {
            self.selection = None;
            return;
        }
        let book = self.book.read(cx);
        let Some(draft) = book.current() else {
            self.selection = None;
            return;
        };
        let body = draft.body();
        let key = Key {
            scene: book.selected(),
            revision: draft.revision(),
            range: position.clamp(body.len()).range(),
        };
        if self.selection.as_ref().is_some_and(|s| s.key == key) {
            return;
        }
        // words_in visits the shorter side. Select All is constant time.
        let len = key.range.len();
        if len.min(body.len() - len) <= 8192 {
            self.selection = Some(SelectionStats {
                words: Some(body.words_in(key.range.clone())),
                key,
                _count: None,
            });
            return;
        }
        let body = body.clone();
        let request = key.clone();
        let task = cx.spawn(async move |this, cx| {
            // A new mouse drag or a keystroke cancels this task.
            cx.background_executor()
                .timer(Duration::from_millis(75))
                .await;
            let range = request.range.clone();
            let count = cx
                .background_spawn(async move { body.words_in(range) })
                .await;
            _ = this.update(cx, |s, cx| {
                if let Some(stats) = &mut s.selection
                    && stats.key == request
                {
                    stats.words = Some(count);
                    cx.notify();
                }
            });
        });
        self.selection = Some(SelectionStats {
            key,
            words: None,
            _count: Some(task),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pending_count_only_displays_known_values() {
        let mut stats = SelectionStats {
            key: Key {
                scene: Id::MANUSCRIPT,
                revision: 1,
                range: 31..50,
            },
            words: None,
            _count: None,
        };
        assert_eq!(stats.label(28, true), "19 caracteres");
        stats.words = Some(4);
        assert_eq!(stats.label(28, true), "4 de 28 palabras · 19 caracteres");
        assert_eq!(stats.label(28, false), "4 palabras");
        stats.words = Some(1);
        stats.key.range = 1..2;
        assert_eq!(stats.label(1, true), "1 palabra · 1 carácter");
    }
}
