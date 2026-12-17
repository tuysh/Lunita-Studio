//! One native menu for the word under the pointer or the caret (Shift+F10).
use super::{Command, Editor, Event, Target};
use crate::widgets::{fit_menu, icon};
use gpui_kit::{
    App, Entity, MouseDownEvent, WeakEntity, Window,
    component::menu::{PopupMenu, PopupMenuItem},
    prelude::*,
};
use lunita_application::{Finding, Issue, Proofreader};
use lunita_domain::{Document, Selection};
use std::sync::Arc;

#[derive(Clone)]
pub(crate) struct Advice {
    pub target: Target,
    pub issue: Issue,
    pub word: String,
    pub original: String,
    pub options: Vec<String>,
}

impl Advice {
    pub fn prepare(target: Target, doc: &Document, reader: &Proofreader, issue: Issue) -> Self {
        let word = doc.slice(issue.range.clone());
        let original = doc.slice(issue.edit_range());
        let options = match issue.finding {
            Finding::Repeated { .. } => vec![String::new()],
            Finding::Spelling => reader.suggestions(&word),
        };
        Self {
            target,
            issue,
            word,
            original,
            options,
        }
    }
    pub fn apply(
        &self,
        index: usize,
        editor: &mut Editor,
        w: &mut Window,
        cx: &mut Context<Editor>,
    ) -> bool {
        let Some(after) = self.options.get(index) else {
            return false;
        };
        editor.correct(
            self.target,
            self.issue.edit_range(),
            &self.original,
            after,
            w,
            cx,
        )
    }
    pub fn choice(&self, idx: usize) -> &str {
        match self.issue.finding {
            Finding::Spelling => &self.options[idx],
            Finding::Repeated { .. } => "Quitar repetición",
        }
    }
}

impl Editor {
    pub(super) fn context_down(
        &mut self,
        event: &MouseDownEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((doc, selected)) = self.snapshot(cx) else {
            return;
        };
        if self.marked.is_some() {
            return;
        }
        self.focus.focus(w, cx);
        let Some(frame) = self.frame.as_ref() else {
            return;
        };
        if !frame.covers(event.position.y) {
            return;
        }
        let at = frame.hit(event.position);
        if !selected.is_empty() && selected.range().contains(&at) {
            return;
        }
        let hit = self.issue_at(at, cx).filter(|issue| {
            frame
                .rectangles(&doc, issue.range.clone())
                .iter()
                .any(|r| r.contains(&event.position))
        });
        let selection = hit.map_or_else(
            || Selection::caret(at),
            |issue| Selection {
                anchor: issue.range.start,
                head: issue.range.end,
            },
        );
        self.select(selection, w, cx);
        self.scroll.reveal = false;
    }

    pub(super) fn context_menu(
        owner: &WeakEntity<Self>,
        menu: PopupMenu,
        w: &mut Window,
        cx: &mut Context<PopupMenu>,
    ) -> PopupMenu {
        let Some(entity) = owner.upgrade() else {
            return menu;
        };
        let editor = entity.read(cx);
        let menu = fit_menu(menu, w).action_context(editor.focus.clone());
        let Some(target) = editor.spelling_target(cx).filter(|_| editor.prefs.spelling) else {
            return commands(&entity, menu, cx);
        };
        let at = editor.position().range().start;
        let Some(issue) = editor
            .issue_at(at, cx)
            .filter(|m| editor.position().is_empty() || editor.position().range() == m.range)
            .cloned()
        else {
            return commands(&entity, menu, cx);
        };
        let Some((doc, _)) = editor.snapshot(cx) else {
            return commands(&entity, menu, cx);
        };
        let reader = editor.book.read(cx).proofreader(&editor.speller);
        let weak = owner.clone();
        cx.spawn_in(w, async move |menu, cx| {
            let advice = cx
                .background_spawn(async move { Advice::prepare(target, &doc, &reader, issue) })
                .await;
            _ = menu.update_in(cx, |menu, w, cx| {
                let Some(editor) = weak.upgrade() else {
                    return;
                };
                menu.rebuild(w, cx, |menu, _, cx| {
                    if editor.read(cx).spelling_target(cx) != Some(advice.target) {
                        return commands(&editor, menu, cx);
                    }
                    let menu = corrections(&editor, menu, advice).separator();
                    commands(&editor, menu, cx)
                });
            });
        })
        .detach();
        commands(&entity, menu.label("Buscando sugerencias…").separator(), cx)
    }
}

fn corrections(editor: &Entity<Editor>, mut menu: PopupMenu, advice: Advice) -> PopupMenu {
    let advice = Arc::new(advice);
    menu = menu.label(if advice.options.is_empty() {
        "Sin sugerencias"
    } else if advice.issue.finding == Finding::Spelling {
        "Ortografía · Español"
    } else {
        "Palabra repetida"
    });
    for i in 0..advice.options.len() {
        let pick = Arc::clone(&advice);
        let owner = editor.downgrade();
        menu = menu.item(
            PopupMenuItem::new(advice.choice(i).to_string())
                .icon(icon("spell-check"))
                .on_click(move |_, w, cx| {
                    _ = owner.update(cx, |e, cx| {
                        pick.apply(i, e, w, cx);
                    });
                }),
        );
    }
    let owner = editor.downgrade();
    let once = Arc::clone(&advice);
    let label = if advice.issue.finding == Finding::Spelling {
        "Omitir esta aparición"
    } else {
        "Conservar repetición"
    };
    menu = menu
        .separator()
        .item(PopupMenuItem::new(label).on_click(move |_, _, cx| {
            _ = owner.update(cx, |e, cx| {
                e.ignore_once(once.target, &once.issue, cx);
            });
        }));
    if advice.issue.finding == Finding::Spelling {
        for (label, remember) in [
            ("Ignorar en esta sesión", false),
            ("Añadir al diccionario de la historia", true),
        ] {
            let word = advice.word.clone();
            let owner = editor.downgrade();
            let target = advice.target;
            menu = menu.item(PopupMenuItem::new(label).on_click(move |_, _, cx| {
                _ = owner.update(cx, |e, cx| {
                    if e.spelling_target(cx) == Some(target) {
                        cx.emit(Event::Word(word.clone(), remember));
                    }
                });
            }));
        }
    }
    menu
}

fn commands(editor: &Entity<Editor>, mut menu: PopupMenu, cx: &App) -> PopupMenu {
    let e = editor.read(cx);
    let writable = e.spelling_target(cx).is_some();
    let empty = e.position().is_empty();
    for (label, command, disabled) in [
        ("Cortar", Command::Cut, empty),
        ("Copiar", Command::Copy, empty),
        ("Pegar", Command::Paste, false),
        ("Pegar sin formato", Command::PastePlain, false),
        ("Seleccionar todo", Command::SelectAll, false),
    ] {
        if !writable && !matches!(command, Command::Copy | Command::SelectAll) {
            continue;
        }
        let owner = editor.downgrade();
        menu = menu.item(
            PopupMenuItem::new(label)
                .disabled(disabled)
                .on_click(move |_, w, cx| {
                    _ = owner.update(cx, |e, cx| e.command(command, w, cx));
                }),
        );
    }
    menu
}
