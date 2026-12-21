//! The bin is a list of recoverable items. A preview reuses the virtual
//! manuscript layout, never the writing toolbar or the metadata inputs.
use super::{Studio, binder::Movement};
use crate::{theme, widgets::*};
use gpui_kit::{
    AnyElement, App, Entity, FocusHandle, FontWeight, KeyDownEvent, Role, ScrollStrategy,
    TestSupportExt as _, UniformListScrollHandle, Window,
    component::{
        ActiveTheme, Disableable, Sizable,
        button::{Button, ButtonVariants},
        h_flex,
        menu::ContextMenuExt,
        v_flex,
    },
    div,
    prelude::*,
    rems, uniform_list,
};
use lunita_application::Workspace;
use lunita_domain::Id;

pub(super) struct Trash {
    pub(super) focus: FocusHandle,
    back: Option<Id>,
    rows: Vec<(Id, usize)>,
    revision: Option<u64>,
    folder: Id,
    range: std::ops::Range<usize>,
    depth: usize,
    cursor: Option<usize>,
    scroll: UniformListScrollHandle,
}

pub(super) fn items(n: usize) -> String {
    if n == 1 {
        "1 elemento".into()
    } else {
        format!("{} elementos", number(n))
    }
}

impl Trash {
    pub(super) fn new(cx: &App) -> Self {
        Self {
            focus: cx.focus_handle().tab_stop(true),
            back: None,
            rows: vec![],
            revision: None,
            folder: Id::TRASH,
            range: 0..0,
            depth: 0,
            cursor: None,
            scroll: UniformListScrollHandle::new(),
        }
    }

    pub(super) fn remember(&mut self, previous: Id, b: &Workspace) {
        if b.project()
            .root(previous)
            .is_some_and(|root| root != Id::TRASH)
        {
            self.back = Some(previous);
        }
        if b.selected() != Id::TRASH {
            self.cursor = self
                .visible()
                .iter()
                .position(|(id, _)| *id == b.selected());
        }
    }

    pub(super) fn start(&mut self) {
        self.cursor = None;
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
    }

    pub(super) fn len(&self) -> usize {
        self.rows.len()
    }

    pub(super) fn count_label(&self) -> String {
        items(self.len())
    }

    fn visible(&self) -> &[(Id, usize)] {
        &self.rows[self.range.clone()]
    }

    pub(super) fn refresh(&mut self, b: &Workspace) {
        let p = b.project();
        let folder = if list_view(b) {
            b.selected()
        } else {
            Id::TRASH
        };
        if self.revision != Some(b.tree_revision()) {
            self.revision = Some(b.tree_revision());
            // Newest discards first. Keep the order within each removed folder.
            self.rows.clear();
            for &id in p.node(Id::TRASH).unwrap().children.iter().rev() {
                self.rows.extend(p.rows(id, |_| true));
            }
        } else if folder == self.folder {
            return;
        }
        if folder != self.folder {
            self.folder = folder;
            self.start();
        }
        // A folder's descendants are contiguous in preorder. Reuse the
        // same list and viewport for a folder without its own prose.
        if let Some(ix) = (folder != Id::TRASH)
            .then(|| self.rows.iter().position(|(id, _)| *id == folder))
            .flatten()
        {
            let start = ix + 1;
            self.depth = self.rows[ix].1 + 1;
            let count = self.rows[start..]
                .iter()
                .take_while(|(_, level)| *level >= self.depth)
                .count();
            self.range = start..start + count;
        } else {
            self.range = 0..self.rows.len();
            self.depth = 0;
        }
        self.cursor = self.cursor.filter(|&ix| ix < self.visible().len());
    }
}

pub(super) fn list_view(b: &Workspace) -> bool {
    let id = b.selected();
    id == Id::TRASH
        || b.project()
            .node(id)
            .is_some_and(|n| n.is_folder() && n.characters == 0 && b.project().in_trash(id))
}

impl Studio {
    pub(super) fn in_trash(&self, cx: &App) -> bool {
        let book = self.book.read(cx);
        book.project().in_trash(book.selected())
    }

    pub(super) fn project_return_target(&self, cx: &App) -> Id {
        let p = self.book.read(cx).project();
        self.trash
            .back
            .filter(|id| p.root(*id).is_some_and(|root| root != Id::TRASH))
            .or_else(|| p.text_neighbors(Id::MANUSCRIPT, true).next())
            .unwrap_or(Id::MANUSCRIPT)
    }

    pub(super) fn trash_back(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let id = if self.book.read(cx).selected() != Id::TRASH {
            Id::TRASH
        } else {
            self.project_return_target(cx)
        };
        self.select(id, w, cx);
    }

    pub(super) fn trash_return(&self, space: f32, cx: &Context<Self>) -> Button {
        let label = if self.book.read(cx).selected() == Id::TRASH {
            "Volver al proyecto"
        } else {
            "Volver a Papelera"
        };
        Button::new("trash-back")
            .ghost()
            .icon(icon("chevron-left"))
            .when(space > 33., |b| b.label(label))
            .accessibility_label(label)
            .tooltip(format!("{label} · Esc"))
            .on_click(cx.listener(|s, _, w, cx| s.trash_back(w, cx)))
    }

    fn trash_key(&mut self, event: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let m = event.keystroke.modifiers;
        if m.alt || m.control || m.platform || self.trash.visible().is_empty() {
            return;
        }
        let last = self.trash.visible().len() - 1;
        let current = self.trash.cursor;
        let next = match event.keystroke.key.as_str() {
            "home" => 0,
            "end" => last,
            "down" => current.map_or(0, |n| (n + 1).min(last)),
            "up" => current.map_or(last, |n| n.saturating_sub(1)),
            "enter" | "delete" if !event.is_held && current.is_some() => {
                let id = self.trash.visible()[current.unwrap()].0;
                if event.keystroke.key == "enter" {
                    self.select(id, w, cx);
                } else {
                    self.confirm_purge(id, w, cx);
                }
                cx.stop_propagation();
                return;
            }
            _ => return,
        };
        self.trash.cursor = Some(next);
        self.trash
            .scroll
            .scroll_to_item(next, ScrollStrategy::Nearest);
        cx.stop_propagation();
        cx.notify();
    }

    fn recover_trash(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        match self
            .book
            .update(cx, |book, _| book.recover_trash_document())
        {
            Ok(id) => {
                self.binder.rebuild(self.book.read(cx).project());
                self.select(id, w, cx);
                self.mode(super::Mode::Write, w, cx);
                self.changed(w, cx);
                self.save(w, cx);
            }
            Err(e) => {
                self.notice = Some(e.to_string());
                cx.notify();
            }
        }
    }

    fn restore_button(
        &self,
        owner: &Entity<Self>,
        id: Id,
        compact: bool,
        primary: bool,
        cx: &App,
    ) -> Button {
        let owner = owner.downgrade();
        let p = self.book.read(cx).project();
        let node = p.node(id).unwrap();
        let destination = p
            .restore_location(id)
            .ok()
            .and_then(|loc| p.node(loc.parent))
            .map_or("Manuscrito", |n| n.title.as_str());
        Button::new(("restore-trash", id.get()))
            .when(primary, |b| b.primary())
            .when(!primary, |b| b.ghost().small())
            .icon(icon("archive-restore"))
            .when(!compact, |b| b.label("Restaurar"))
            .accessibility_label(format!("Restaurar {}", node.title))
            .tooltip(format!("Restaurar en «{destination}»"))
            .on_click(move |_, w, cx| {
                cx.stop_propagation();
                _ = owner.update(cx, |s, cx| s.move_item(id, Movement::Restore, w, cx));
            })
    }

    fn trash_row(
        owner: &Entity<Self>,
        ix: usize,
        width: f32,
        short: bool,
        w: &Window,
        cx: &App,
    ) -> AnyElement {
        let s = owner.read(cx);
        let (id, depth) = s.trash.visible()[ix];
        let t = cx.theme();
        let b = s.book.read(cx);
        let p = b.project();
        let node = p.node(id).unwrap();
        let compact = width < 32.;
        let focused = s.trash.focus.is_focused(w) && s.trash.cursor == Some(ix);
        let open = owner.downgrade();
        let menu = owner.downgrade();
        let parent = if depth == 0 {
            p.restore_location(id).ok().map(|loc| loc.parent)
        } else {
            node.parent
        }
        .and_then(|key| p.node(key));
        let location = parent.map_or("Manuscrito", |p| p.title.as_str());
        let words = word_label(b.section(id).map_or(node.words, |part| part.words));
        let description = if width < 44. {
            format!("{location}  ·  {words}")
        } else {
            location.to_owned()
        };
        let symbol = if node.is_folder() {
            "folder"
        } else {
            "file-text"
        };
        h_flex()
            .id(("trash-item", id.get()))
            .w_full()
            .h(rems(if short { 3.35 } else { 4.55 }))
            .pl(rems(
                0.65 + (depth - s.trash.depth).min(if compact { 2 } else { 5 }) as f32 * 1.25,
            ))
            .pr_2()
            .gap(rems(if compact { 0.55 } else { 0.95 }))
            .cursor_pointer()
            .role(Role::ListBoxOption)
            .aria_label(format!("Leer {}", node.title))
            .aria_selected(focused)
            .test_support()
            .border_b_1()
            .border_color(t.border)
            .when(focused, |r| r.bg(t.sidebar_accent))
            .hover(|r| r.bg(t.list_hover))
            .child(
                h_flex()
                    .justify_center()
                    .flex_none()
                    .size(rems(if compact { 1.5 } else { 2.3 }))
                    .rounded_lg()
                    .text_color(if node.is_folder() {
                        t.primary
                    } else {
                        t.muted_foreground
                    })
                    .bg(if node.is_folder() {
                        t.primary.opacity(0.10)
                    } else {
                        t.muted
                    })
                    .child(icon(symbol).size_4()),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .child(
                        div()
                            .truncate()
                            .text_size(rems(0.93))
                            .font_weight(FontWeight::MEDIUM)
                            .child(node.title.clone()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(tiny())
                            .text_color(t.muted_foreground)
                            .child(description),
                    ),
            )
            .when(width >= 44., |r| {
                r.child(
                    div()
                        .text_size(rems(0.82))
                        .mr_3()
                        .text_color(t.muted_foreground)
                        .child(words),
                )
            })
            .child(s.restore_button(owner, id, compact, false, cx))
            .on_click(move |_, w, cx| {
                _ = open.update(cx, |s, cx| s.select(id, w, cx));
            })
            .context_menu(move |m, w, cx| match menu.upgrade() {
                Some(owner) => Self::item_menu(&owner, id, fit_menu(m, w), cx),
                None => m,
            })
            .into_any_element()
    }

    fn preview_actions(&self, id: Id, width: f32, short: bool, cx: &Context<Self>) -> AnyElement {
        let t = cx.theme();
        let compact = width < 32.;
        let title = self.book.read(cx).project().node(id).unwrap().title.clone();
        h_flex()
            .flex_none()
            .px(rems(if compact { 0.65 } else { 1.25 }))
            .gap_2()
            .h(rems(if short { 2.85 } else { 3.6 }))
            .bg(t.sidebar)
            .border_b_1()
            .border_color(t.border)
            .child(icon("lock").text_color(t.primary).size_4())
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .child("Solo lectura"),
            )
            .when(width > 49., |r| {
                r.child(rule(cx)).child(
                    div()
                        .text_sm()
                        .text_color(t.muted_foreground)
                        .child("Restaura el elemento para editarlo."),
                )
            })
            .child(div().flex_1())
            .child(
                Button::new("purge-item")
                    .ghost()
                    .icon(icon("trash"))
                    .when(!compact, |b| b.label("Eliminar…"))
                    .accessibility_label("Eliminar definitivamente")
                    .tooltip(format!("Eliminar «{title}» definitivamente"))
                    .on_click(cx.listener(move |s, _, w, cx| s.confirm_purge(id, w, cx))),
            )
            .child(self.restore_button(&cx.entity(), id, width < 21., true, cx))
            .into_any_element()
    }

    fn legacy_document(&self, width: f32, short: bool, cx: &Context<Self>) -> AnyElement {
        let book = self.book.read(cx);
        let narrow = short || width < 36.;
        let t = cx.theme();
        h_flex()
            .flex_none()
            .my_2()
            .p_2()
            .gap_2()
            .rounded_lg()
            .bg(t.primary.opacity(0.08))
            .when(!narrow, |r| {
                r.child(icon("sticky-note").text_color(t.primary))
            })
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .child("Texto anterior de Papelera"),
                    )
                    .child(
                        div()
                            .text_size(tiny())
                            .text_color(t.muted_foreground)
                            .child(if narrow {
                                "Se conserva al vaciar."
                            } else {
                                "Lo escribiste en la carpeta. Se conserva al vaciar la papelera."
                            }),
                    ),
            )
            .child(
                Button::new("recover-trash-document")
                    .outline()
                    .disabled(book.current().is_none())
                    .label(if narrow {
                        "Recuperar"
                    } else {
                        "Recuperar en Investigación"
                    })
                    .accessibility_label("Recuperar en Investigación")
                    .tooltip("Mover el texto, las notas y las instantáneas a Investigación")
                    .on_click(cx.listener(|s, _, w, cx| s.recover_trash(w, cx))),
            )
            .into_any_element()
    }

    fn empty_state(
        &self,
        root: bool,
        compact: bool,
        short: bool,
        legacy: bool,
        cx: &App,
    ) -> AnyElement {
        let t = cx.theme();
        let title = if root {
            "La papelera está vacía"
        } else {
            "La carpeta está vacía"
        };
        let room = !(short && (legacy || !root));
        v_flex()
            .flex_1()
            .min_h_0()
            .items_center()
            .justify_center()
            .gap(rems(if short { 0.35 } else { 0.8 }))
            .text_center()
            .when(room, |v| v.child(
                h_flex()
                    .justify_center()
                    .size(rems(if short { 2.9 } else { 4.25 }))
                    .rounded_full()
                    .bg(t.primary.opacity(0.09))
                    .text_color(t.primary)
                    .child(icon(if root { "trash" } else { "folder" })
                        .size(rems(if short { 1.3 } else { 1.85 })))
            ))
            .child(div().font_family(theme::PROSE).font_weight(FontWeight::SEMIBOLD)
                .text_size(rems(if short || compact { 1.32 } else { 1.88 })).child(title))
            .when(root && room, |v| v.child(
                div().max_w(rems(24.)).text_sm().text_color(t.muted_foreground)
                    .child("Aquí podrás recuperar escenas y carpetas. No se borran automáticamente.")
            ))
            .into_any_element()
    }

    fn trash_list(&self, width: f32, short: bool, cx: &Context<Self>) -> AnyElement {
        let b = self.book.read(cx);
        let t = cx.theme();
        let owner = cx.entity();
        let folder = self.trash.folder;
        let root = folder == Id::TRASH;
        let title = b.project().node(folder).unwrap().title.clone();
        let count = self.trash.visible().len();
        let empty = count == 0;
        let compact = width < 32.;
        let legacy = root && b.has_trash_document();
        let label = items(count);
        let header = h_flex()
            .flex_none()
            .gap_3()
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_family(theme::PROSE)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(rems(if short || compact { 1.52 } else { 2.22 }))
                    .child(title.clone()),
            )
            .when(!compact && !empty, |r| {
                r.child(
                    div()
                        .flex_none()
                        .rounded_md()
                        .px_2()
                        .py_0p5()
                        .bg(t.muted)
                        .text_color(t.muted_foreground)
                        .text_size(tiny())
                        .child(label.clone()),
                )
            })
            .child(div().flex_1())
            .when(root && !empty, |r| {
                r.child(
                    Button::new("empty-trash")
                        .danger()
                        .outline()
                        .icon(icon("trash"))
                        .label(if compact {
                            "Vaciar…"
                        } else {
                            "Vaciar papelera…"
                        })
                        .accessibility_label("Vaciar papelera")
                        .tooltip("Eliminar definitivamente todos los elementos de la papelera")
                        .on_click(cx.listener(|s, _, w, cx| s.confirm_purge(Id::TRASH, w, cx))),
                )
            });
        let guide = match (root, compact) {
            (true, true) => format!("{label} · Sin borrado automático."),
            (true, false) => {
                "Abre un elemento para leerlo. Nada se elimina automáticamente.".into()
            }
            (false, true) => format!("{label} en esta carpeta."),
            (false, false) => "Al restaurar la carpeta, recuperarás también su contenido.".into(),
        };
        let rows = uniform_list("discarded", count, move |range, w, cx| {
            range
                .map(|ix| Self::trash_row(&owner, ix, width, short, w, cx))
                .collect::<Vec<_>>()
        })
        .track_scroll(&self.trash.scroll)
        .size_full();
        let padding = if short {
            0.45
        } else if compact {
            1.25
        } else {
            3.3
        };
        let list = v_flex()
            .w_full()
            .max_w(rems(54.))
            .h_full()
            .pt(rems(padding))
            .when(!root || !empty || legacy, |v| v.child(header))
            .when(!empty && !short, |v| {
                v.child(
                    div()
                        .mt_1()
                        .text_sm()
                        .text_color(t.muted_foreground)
                        .child(guide),
                )
            })
            .when(legacy, |v| v.child(self.legacy_document(width, short, cx)))
            .when(empty, |v| {
                v.child(self.empty_state(root, compact, short, legacy, cx))
            })
            .when(!empty, |v| {
                v.child(
                    div()
                        .mt(rems(if short { 0.35 } else { 1.55 }))
                        .flex_1()
                        .min_h_0()
                        .border_t_1()
                        .border_color(t.border)
                        .child(rows),
                )
            });
        v_flex()
            .id("trash")
            .track_focus(&self.trash.focus)
            .role(Role::ListBox)
            .aria_label(format!("{title} · {label}"))
            .test_support()
            .on_key_down(cx.listener(Self::trash_key))
            .size_full()
            .items_center()
            .px(rems(if compact { 0.75 } else { 2.0 }))
            .child(list)
            .into_any_element()
    }

    pub(super) fn trash_surface(&self, width: f32, short: bool, cx: &Context<Self>) -> AnyElement {
        let b = self.book.read(cx);
        let id = b.selected();
        let body = if list_view(b) {
            self.trash_list(width, short, cx)
        } else {
            self.editor.clone().into_any_element()
        };
        v_flex()
            .size_full()
            .when(id != Id::TRASH, |v| {
                v.child(self.preview_actions(id, width, short, cx))
            })
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
    }
}
