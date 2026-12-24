//! One native menu for the word under the pointer or the caret (Shift+F10).
use super::{Command, Editor, Event, Frame, Target};
use crate::widgets::{fit_menu, icon};
use gpui_kit::{
    App, Entity, MouseDownEvent, Pixels, Point, WeakEntity, Window,
    component::menu::{PopupMenu, PopupMenuItem},
    prelude::*,
};
use lunita_application::{Finding, Issue, Proofreader};
use lunita_domain::{Document, Id, Selection};
use std::sync::Arc;

#[derive(Clone)]
pub(crate) struct Advice {
    pub issue: Issue,
    pub word: String,
    pub original: String,
    pub options: Vec<String>,
}

impl Advice {
    pub fn prepare(doc: &Document, reader: &Proofreader, issue: Issue) -> Self {
        let word = doc.slice(issue.range.clone());
        let original = doc.slice(issue.edit_range());
        let options = match issue.finding {
            Finding::Repeated { .. } => vec![String::new()],
            Finding::Spelling => reader.suggestions(&word),
        };
        Self {
            issue,
            word,
            original,
            options,
        }
    }
    pub fn apply(
        &self,
        target: Target,
        index: usize,
        editor: &mut Editor,
        w: &mut Window,
        cx: &mut Context<Editor>,
    ) -> bool {
        let Some(after) = self.options.get(index) else {
            return false;
        };
        editor.correct(
            target,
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
    pub(super) fn context_selection(
        &self,
        id: Id,
        doc: &Document,
        frame: &Frame,
        point: Point<Pixels>,
        cx: &App,
    ) -> (Selection, bool) {
        if let Some(at) = frame.picture_at(point) {
            return (
                Selection {
                    anchor: at,
                    head: at + 1,
                },
                false,
            );
        }
        let at = frame.hit(point);
        let in_glyph = |index| {
            doc.char_at(index).is_some_and(char::is_alphabetic)
                && frame
                    .rectangles(doc, index..index + 1)
                    .iter()
                    .any(|r| r.contains(&point))
        };
        let word = in_glyph(at) || (at > 0 && in_glyph(at - 1));
        let selection = if word
            && self.prefs.spelling
            && let Some(issue) = self.issue_at(id, at, cx)
        {
            Selection {
                anchor: issue.range.start,
                head: issue.range.end,
            }
        } else {
            Selection::caret(at)
        };
        (selection, word)
    }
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
        if self.context_neighbor(event.position, cx) {
            return;
        }
        let Some(frame) = self.frame.as_ref() else {
            return;
        };
        let at = frame.hit(event.position);
        if !selected.is_empty()
            && selected.range().contains(&at)
            && frame
                .rectangles(&doc, selected.range())
                .iter()
                .any(|r| r.contains(&event.position))
        {
            self.pointer_word = Some(true);
            return;
        }
        let (selection, word) = self.context_selection(self.id, &doc, frame, event.position, cx);
        self.pointer_word = Some(word);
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
        // GPUI builds the menu after the pointer event and any scene switch.
        // A keyboard request has no pointer and uses the caret instead.
        let word = entity
            .update(cx, |e, _| e.pointer_word.take())
            .unwrap_or(true);
        let editor = entity.read(cx);
        let menu = fit_menu(menu, w).action_context(editor.focus.clone());
        let range = editor.position().range();
        if !editor.read_only(cx)
            && range.len() == 1
            && let Some((doc, _)) = editor.snapshot(cx)
            && let Some(image) = doc.pictures().get(&range.start)
        {
            let layout = image.layout;
            let owner = entity.downgrade();
            let menu = menu.submenu("Tamaño de imagen", w, cx, move |mut menu, w, _| {
                for percent in [None, Some(25), Some(50), Some(75), Some(100)] {
                    let owner = owner.clone();
                    let label =
                        percent.map_or_else(|| "Automático".to_string(), |p| format!("{p} %"));
                    menu = menu.item(
                        PopupMenuItem::new(label)
                            .checked(layout.width() == percent)
                            .on_click(move |_, w, cx| {
                                _ = owner.update(cx, |e, cx| {
                                    e.command(
                                        Command::FormatPicture(layout.with_width(percent)),
                                        w,
                                        cx,
                                    )
                                });
                            }),
                    );
                }
                fit_menu(menu, w)
            });
            let mut menu = menu;
            for (alignment, symbol, title) in super::picture::ALIGNMENTS {
                let owner = entity.downgrade();
                let mut next = layout;
                next.alignment = alignment;
                menu = menu.item(
                    PopupMenuItem::new(title)
                        .checked(layout.alignment == alignment)
                        .icon(icon(symbol))
                        .on_click(move |_, w, cx| {
                            _ = owner
                                .update(cx, |e, cx| e.command(Command::FormatPicture(next), w, cx));
                        }),
                );
            }
            return commands(&entity, menu.separator(), cx);
        }
        let Some(target) = editor
            .spelling_target(cx)
            .filter(|_| word && editor.prefs.spelling)
        else {
            return commands(&entity, menu, cx);
        };
        let selection = editor.position();
        let range = selection.range();
        let at = range.start;
        let Some((doc, _)) = editor.snapshot(cx) else {
            return commands(&entity, menu, cx);
        };
        if range.len() > 128
            || !(doc.char_at(at).is_some_and(char::is_alphabetic)
                || (at > 0 && doc.char_at(at - 1).is_some_and(char::is_alphabetic)))
        {
            return commands(&entity, menu, cx);
        }
        let reader = editor
            .book
            .read(cx)
            .proofreader_for(target.id, &editor.speller);
        let weak = owner.clone();
        // Recheck the word even during the live scan's debounce. An old
        // underline alone must never authorize a replacement.
        cx.spawn_in(w, async move |menu, cx| {
            let advice = cx
                .background_spawn(async move {
                    let issue = reader.at(&doc, at)?;
                    if !selection.is_empty() && range != issue.range {
                        return None;
                    }
                    Some(Advice::prepare(&doc, &reader, issue))
                })
                .await;
            _ = menu.update_in(cx, |menu, w, cx| {
                let Some(editor) = weak.upgrade() else {
                    return;
                };
                menu.rebuild(w, cx, |menu, _, cx| {
                    let Some(advice) = advice.filter(|_| {
                        editor.read(cx).spelling_target(cx) == Some(target)
                            && editor.read(cx).position() == selection
                    }) else {
                        return commands(&editor, menu, cx);
                    };
                    let menu = corrections(&editor, menu, target, advice).separator();
                    commands(&editor, menu, cx)
                });
            });
        })
        .detach();
        commands(&entity, menu.label("Buscando sugerencias…").separator(), cx)
    }
}

fn corrections(
    editor: &Entity<Editor>,
    mut menu: PopupMenu,
    target: Target,
    advice: Advice,
) -> PopupMenu {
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
                        pick.apply(target, i, e, w, cx);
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
                e.ignore_once(target, &once.issue, cx);
            });
        }));
    if advice.issue.finding == Finding::Spelling {
        for (label, remember) in [
            ("Ignorar en esta sesión", false),
            ("Añadir al diccionario de la historia", true),
        ] {
            let word = advice.word.clone();
            let owner = editor.downgrade();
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
    if writable && !empty {
        menu = menu
            .item(
                PopupMenuItem::new("Comentar selección")
                    .icon(icon("message-square-plus"))
                    .action(Box::new(crate::studio::NewComment)),
            )
            .separator();
    }
    if writable
        && e.book
            .read(cx)
            .project()
            .comments(e.id)
            .is_some_and(|c| !c.all().is_empty())
    {
        menu = menu
            .item(
                PopupMenuItem::new("Ver comentarios")
                    .icon(icon("message-square-text"))
                    .action(Box::new(crate::studio::ShowComments)),
            )
            .separator();
    }
    for (label, command, disabled) in [
        ("Cortar", Command::Cut, empty),
        ("Copiar", Command::Copy, empty),
        ("Pegar", Command::Paste, false),
        ("Pegar sin formato", Command::PastePlain, false),
        ("Insertar imagen…", Command::Picture, false),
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
