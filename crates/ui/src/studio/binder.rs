//! The tree keeps expansion and view position separate from the manuscript.
use super::{Studio, forms::Field};
use crate::{theme, widgets::*};
use gpui_kit::{
    AnyElement, App, Entity, FocusHandle, KeyDownEvent, Role, ScrollStrategy, TestSupportExt as _,
    UniformListScrollHandle, Window,
    component::{
        ActiveTheme, Sizable,
        button::{Button, ButtonVariants},
        h_flex,
        menu::{ContextMenuExt, DropdownMenu, PopupMenu, PopupMenuItem},
        tooltip::Tooltip,
        v_flex,
    },
    div,
    prelude::*,
    relative, rems, uniform_list,
};
use lunita_application::{Result, Workspace};
use lunita_domain::{Id, Kind, Location, Node, Project, Status};
use std::collections::BTreeSet;

// Give short outlines the full line height. Reduce it only as far as
// necessary to fit more entries, then let the virtual list scroll.
fn row_height(height: f32, rows: usize) -> f32 {
    let footer = if height < 32. { 3.4 } else { 5.84 };
    // Allow for rounding to whole pixels at different display scales.
    let space = height - title_height(height) - footer;
    (space / rows.max(1) as f32 - 0.06).clamp(2.14, 2.78)
}

// Reserve the same disclosure column for siblings so their icons and titles line up.
fn indentation(depth: usize, compact: bool) -> f32 {
    let step = if compact { 0.625 } else { 0.875 };
    0.23 + step * depth.min(7) as f32
}

pub(super) struct Binder {
    pub(super) expanded: BTreeSet<Id>,
    rows: Vec<(Id, usize)>,
    scroll: UniformListScrollHandle,
    pub(super) focus: FocusHandle,
}
impl Binder {
    pub(super) fn new(book: &Workspace, expanded: Option<&[Id]>, cx: &App) -> Self {
        let mut this = Self {
            expanded: expanded
                .unwrap_or(&[Id::MANUSCRIPT])
                .iter()
                .copied()
                .filter(|id| book.project().node(*id).is_some_and(|n| n.is_folder()))
                .collect(),
            rows: vec![],
            scroll: UniformListScrollHandle::new(),
            focus: cx.focus_handle().tab_stop(true),
        };
        this.reveal(book.selected(), book);
        this
    }
    pub(super) fn rebuild(&mut self, p: &Project) {
        self.rows = Id::ROOTS
            .into_iter()
            .flat_map(|root| p.rows(root, |id| self.expanded.contains(&id)))
            .collect();
    }
    pub(super) fn reveal(&mut self, id: Id, book: &Workspace) {
        if !self.rows.iter().any(|(key, _)| *key == id) {
            self.expanded.extend(book.project().ancestors(id));
            self.rebuild(book.project());
        }
        if let Some(ix) = self.rows.iter().position(|(key, _)| *key == id) {
            self.scroll.scroll_to_item(ix, ScrollStrategy::Nearest);
        }
    }
}

#[derive(Clone)]
pub(super) struct Drag {
    pub(super) id: Id,
    title: String,
    symbol: &'static str,
}

impl From<&Node> for Drag {
    fn from(node: &Node) -> Self {
        Self {
            id: node.id,
            title: node.title.clone(),
            symbol: node_icon(node, false),
        }
    }
}

impl Render for Drag {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .gap_2()
            .rounded_md()
            .bg(cx.theme().popover)
            .border_1()
            .border_color(cx.theme().primary)
            .text_color(cx.theme().foreground)
            .py_2()
            .px_3()
            .text_sm()
            .shadow_md()
            .child(icon(self.symbol))
            .child(self.title.clone())
    }
}

#[derive(Clone, Copy)]
pub(super) enum Movement {
    Up,
    Down,
    In,
    Out,
    Trash,
    Drop(Id),
    Restore,
    Undo,
}

fn location(p: &Project, id: Id, how: Movement) -> Option<Location> {
    if p.in_trash(id) && !matches!(how, Movement::Drop(_)) {
        return None;
    }
    let origin = p.location(id)?;
    let siblings = &p.node(origin.parent)?.children;
    match how {
        Movement::Up => Some(Location {
            index: origin.index.checked_sub(1)?,
            ..origin
        }),
        Movement::Down if origin.index + 1 < siblings.len() => Some(Location {
            index: origin.index + 1,
            ..origin
        }),
        Movement::In => {
            let prev = *siblings.get(origin.index.checked_sub(1)?)?;
            p.node(prev)?.is_folder().then(|| Location::end(prev))
        }
        Movement::Out => {
            let outer = p.location(origin.parent)?;
            Some(Location {
                index: outer.index + 1,
                ..outer
            })
        }
        Movement::Trash => Some(Location::end(Id::TRASH)),
        Movement::Drop(target) if id != target => {
            if p.in_trash(target) {
                return (!p.in_trash(id)).then_some(Location::end(Id::TRASH));
            }
            if p.node(target)?.is_folder() {
                return Some(Location::end(target));
            }
            let at = p.location(target)?;
            // For siblings, dropping down puts the source after the target.
            Some(at)
        }
        _ => None,
    }
}

impl Studio {
    pub(super) fn add_here(&self, kind: Kind, w: &mut Window, cx: &mut Context<Self>) {
        let b = self.book.read(cx);
        let selected = b.project().node(b.selected()).unwrap();
        let parent = if b.project().in_trash(b.selected()) {
            Id::MANUSCRIPT
        } else if selected.is_folder() {
            b.selected()
        } else {
            selected.parent.unwrap_or(Id::MANUSCRIPT)
        };
        self.prompt(Field::Add(parent, kind), w, cx);
    }
    pub(super) fn drop_item(&mut self, id: Id, to: Id, w: &mut Window, cx: &mut Context<Self>) {
        self.move_item(id, Movement::Drop(to), w, cx);
    }
    pub(super) fn move_item(
        &mut self,
        id: Id,
        how: Movement,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let result = self.book.update(cx, |b, _| -> Result<Option<Id>> {
            match how {
                Movement::Undo => return b.undo_move(),
                Movement::Restore => b.restore(id)?,
                _ => {
                    let Some(dest) = location(b.project(), id, how) else {
                        return Ok(None);
                    };
                    b.relocate(id, dest)?;
                }
            }
            Ok(Some(id))
        });
        match result {
            Ok(Some(id)) => {
                self.binder.rebuild(self.book.read(cx).project());
                if self.book.read(cx).project().in_trash(id) {
                    self.select(Id::TRASH, w, cx);
                    self.trash.start();
                } else {
                    self.select(id, w, cx);
                }
                if matches!(how, Movement::Restore) {
                    self.mode(super::Mode::Write, w, cx);
                } else {
                    self.binder.focus.focus(w, cx);
                }
                self.changed(w, cx);
            }
            Ok(None) => (),
            Err(e) => {
                self.notice = Some(e.to_string());
                cx.notify();
            }
        }
    }
    pub(super) fn purge(&mut self, id: Id, w: &mut Window, cx: &mut Context<Self>) {
        match self.book.update(cx, |b, _| {
            if id == Id::TRASH {
                b.empty_trash()
            } else {
                b.purge(id)
            }
        }) {
            Ok(_) => {
                let b = self.book.read(cx);
                self.binder
                    .expanded
                    .retain(|key| b.project().node(*key).is_some());
                self.binder.rebuild(b.project());
                self.select(b.selected(), w, cx);
                self.changed(w, cx);
                self.save(w, cx);
            }
            Err(e) => {
                self.notice = Some(e.to_string());
                cx.notify();
            }
        }
    }
    fn toggle_folder(&mut self, id: Id, cx: &mut Context<Self>) {
        if !self.binder.expanded.remove(&id) {
            self.binder.expanded.insert(id);
        }
        self.binder.rebuild(self.book.read(cx).project());
        cx.notify();
    }
    fn tree_key(&mut self, event: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let stroke = &event.keystroke;
        let m = stroke.modifiers;
        if m.alt || m.platform {
            return;
        }
        let b = self.book.read(cx);
        let id = b.selected();
        let p = b.project();
        let row = p.node(id).unwrap();
        let key = stroke.key.as_str();
        if m.control {
            let how = match (m.shift, key) {
                (true, "up") => Movement::Up,
                (true, "down") => Movement::Down,
                (true, "right") => Movement::In,
                (true, "left") => Movement::Out,
                (false, "z") => Movement::Undo,
                _ => return,
            };
            self.move_item(id, how, w, cx);
        } else {
            let rows = &self.binder.rows;
            let ix = rows
                .iter()
                .position(|(key, _)| *key == id)
                .unwrap_or_default();
            let next = match key {
                "home" => Some(0),
                "end" => rows.len().checked_sub(1),
                "up" => ix.checked_sub(1),
                "down" => Some(ix + 1),
                "left" if self.binder.expanded.contains(&id) => {
                    self.toggle_folder(id, cx);
                    None
                }
                "left" => rows.iter().position(|(key, _)| Some(*key) == row.parent),
                "right" if row.is_folder() && !self.binder.expanded.contains(&id) => {
                    self.toggle_folder(id, cx);
                    None
                }
                "right" if !row.children.is_empty() => Some(ix + 1),
                "enter" => {
                    self.dismiss_drawer(w, cx);
                    None
                }
                "f2" if !id.is_root() && !p.in_trash(id) => {
                    self.prompt(Field::Rename(id), w, cx);
                    None
                }
                "delete" if !id.is_root() && !event.is_held => {
                    if p.in_trash(id) {
                        self.confirm_purge(id, w, cx)
                    } else {
                        self.move_item(id, Movement::Trash, w, cx)
                    }
                    None
                }
                _ => return,
            };
            if let Some(&(id, _)) = next.and_then(|i| self.binder.rows.get(i)) {
                self.select(id, w, cx);
                self.binder.focus.focus(w, cx);
            }
        }
        cx.stop_propagation();
        cx.notify();
    }
    pub(super) fn item_menu(
        owner: &Entity<Self>,
        id: Id,
        mut menu: PopupMenu,
        cx: &App,
    ) -> PopupMenu {
        let studio = owner.read(cx);
        let b = studio.book.read(cx);
        let p = b.project();
        let Some(node) = p.node(id) else { return menu };
        let in_trash = p.in_trash(id);
        let field = |label, name, field| {
            let weak = owner.downgrade();
            PopupMenuItem::new(label)
                .icon(icon(name))
                .on_click(move |_, w, cx| {
                    _ = weak.update(cx, |s, cx| s.prompt(field, w, cx));
                })
        };
        let movement = |label, name, how| {
            let weak = owner.downgrade();
            PopupMenuItem::new(label)
                .icon(icon(name))
                .on_click(move |_, w, cx| {
                    _ = weak.update(cx, |s, cx| s.move_item(id, how, w, cx));
                })
        };
        if !in_trash && node.is_folder() {
            menu = menu
                .item(field(
                    "Nueva escena",
                    "file-plus",
                    Field::Add(id, Kind::Text),
                ))
                .item(field(
                    "Nueva carpeta",
                    "folder-plus",
                    Field::Add(id, Kind::Folder),
                ));
        }
        if id == Id::MANUSCRIPT {
            menu = menu
                .separator()
                .item(field("Nombre del proyecto", "pencil", Field::ProjectName))
                .item(field("Meta del manuscrito", "target", Field::BookGoal));
        }
        if id == Id::TRASH {
            let weak = owner.downgrade();
            menu = menu.item(
                PopupMenuItem::new("Vaciar papelera…")
                    .danger()
                    .disabled(node.children.is_empty())
                    .icon(icon("trash"))
                    .on_click(move |_, w, cx| {
                        _ = weak.update(cx, |s, cx| s.confirm_purge(id, w, cx));
                    }),
            );
        }
        if !id.is_root() {
            if in_trash {
                let weak = owner.downgrade();
                menu = menu
                    .item(movement("Restaurar", "archive-restore", Movement::Restore))
                    .item(
                        PopupMenuItem::new("Eliminar definitivamente…")
                            .danger()
                            .icon(icon("trash"))
                            .on_click(move |_, w, cx| {
                                _ = weak.update(cx, |s, cx| s.confirm_purge(id, w, cx));
                            }),
                    );
            } else {
                menu = menu
                    .item(field("Cambiar título", "pencil", Field::Rename(id)))
                    .item(field("Etiqueta", "tag", Field::Tag(id)))
                    .item(field("Meta de palabras", "target", Field::Goal(id)))
                    .when(b.draft(id).is_some(), |m| {
                        m.item(field(
                            "Nueva instantánea",
                            "clock-plus",
                            Field::Snapshot(id),
                        ))
                    })
                    .separator();
                for (name, symbol, how) in [
                    ("Subir", "arrow-up", Movement::Up),
                    ("Bajar", "arrow-down", Movement::Down),
                    ("Anidar", "list-indent-increase", Movement::In),
                    ("Sacar de la carpeta", "list-indent-decrease", Movement::Out),
                ] {
                    menu = menu
                        .item(movement(name, symbol, how).disabled(location(p, id, how).is_none()));
                }
                menu = menu
                    .separator()
                    .item(movement("Mover a la papelera", "trash", Movement::Trash).danger());
            }
        }
        if b.has_move() {
            menu = menu
                .separator()
                .item(movement("Deshacer movimiento", "undo-2", Movement::Undo));
        }
        if menu.is_empty() {
            menu = menu.label(node.title.clone())
        }
        menu
    }

    fn tree_row(owner: &Entity<Self>, ix: usize, w: &Window, cx: &App) -> AnyElement {
        let this = owner.read(cx);
        let (id, depth) = this.binder.rows[ix];
        let b = this.book.read(cx);
        let node = b.project().node(id).unwrap();
        let active = b.selected() == id;
        let focused = this.binder.focus.is_focused(w);
        let open = this.binder.expanded.contains(&id);
        let folder = node.is_folder();
        let kind = if folder { "Carpeta" } else { "Texto" };
        let compact = this.prefs.left_width < 15.;
        let manuscript = id == Id::MANUSCRIPT;
        let research = id == Id::RESEARCH;
        let toggle = owner.downgrade();
        let pick = owner.downgrade();
        let drop = owner.downgrade();
        let context = owner.downgrade();
        let t = cx.theme();
        let ink = if active {
            t.foreground
        } else {
            t.sidebar_foreground
        };
        let control = div()
            .id(("expand", id.get()))
            .size(rems(1.26))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .when(!node.children.is_empty(), |el| {
                let action = if open { "Plegar" } else { "Desplegar" };
                el.role(Role::Button)
                    .aria_expanded(open)
                    .aria_label(format!("{action} {}", node.title))
                    .cursor_pointer()
                    .rounded_sm()
                    .hover(|d| d.bg(t.primary.opacity(0.12)))
                    .child(
                        icon(if open {
                            "chevron-down"
                        } else {
                            "chevron-right"
                        })
                        .size_4(),
                    )
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        _ = toggle.update(cx, |s, cx| s.toggle_folder(id, cx));
                    })
            })
            .test_support();
        let visual = h_flex()
            .id(("tree-item", id.get()))
            .role(Role::TreeItem)
            .aria_level(depth + 1)
            .aria_label(if id == Id::TRASH {
                format!("Papelera · {}", this.trash.count_label())
            } else if id.is_root() {
                node.title.clone()
            } else {
                format!("{} · {kind} · {}", node.title, node.details.status.label())
            })
            .aria_selected(active)
            .when(!node.children.is_empty(), |el| el.aria_expanded(open))
            .test_support()
            .w_full()
            .h_full()
            .relative()
            .px(rems(if compact { 0.3 } else { 0.49 }))
            .gap(rems(if compact { 0.125 } else { 0.25 }))
            .rounded_md()
            .cursor_pointer()
            .text_size(rems(1.0))
            .text_color(ink)
            .when(folder || active, |e| {
                e.font_weight(gpui_kit::FontWeight::MEDIUM)
            })
            .when(active, |e| {
                e.bg(t.sidebar_accent).child(
                    div()
                        .absolute()
                        .left_0()
                        .w(rems(0.16))
                        .top_1()
                        .bottom_1()
                        .rounded_full()
                        .bg(t.primary),
                )
            })
            .when(active && focused, |e| e.border_1().border_color(t.ring))
            .when(!active, |e| e.hover(|el| el.bg(t.list_hover)))
            .child(control)
            .child(
                icon(node_icon(node, open))
                    .flex_none()
                    .size(rems(1.06))
                    .text_color(if active || manuscript {
                        t.primary
                    } else if folder {
                        ink
                    } else {
                        t.muted_foreground
                    }),
            )
            .child(
                div()
                    .pl_0p5()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .id(("tree-title", id.get()))
                    .when(!id.is_root(), |el| {
                        let tip = format!("{kind} · {}", node.title);
                        el.tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx))
                    })
                    .child(node.title.clone()),
            )
            .when(id == Id::TRASH && !node.children.is_empty(), |e| {
                e.child(
                    div()
                        .flex_none()
                        .px_1p5()
                        .rounded_md()
                        .bg(t.primary.opacity(0.10))
                        .text_size(tiny())
                        .text_color(t.primary)
                        .child(number(this.trash.len())),
                )
            })
            .when(manuscript || research, |el| {
                let mut parent = b.selected();
                let book = b.project();
                if book.root(parent) != Some(id) {
                    parent = id;
                } else if let Some(n) = book.node(parent)
                    && !n.is_folder()
                {
                    parent = n.parent.unwrap_or(id);
                }
                let title = book
                    .node(parent)
                    .map(|n| n.title.clone())
                    .unwrap_or_default();
                let add = owner.downgrade();
                el.child(
                    tool(("add", id.get()), "plus", format!("Añadir en {title}"))
                        .small()
                        .dropdown_menu(move |menu, w, _| {
                            let item = |kind, label, symbol| {
                                let owner = add.clone();
                                PopupMenuItem::new(label).icon(icon(symbol)).on_click(
                                    move |_, w, cx| {
                                        _ = owner.update(cx, |s, cx| {
                                            s.prompt(Field::Add(parent, kind), w, cx)
                                        });
                                    },
                                )
                            };
                            fit_menu(menu, w)
                                .label(title.clone())
                                .item(item(
                                    Kind::Text,
                                    if research {
                                        "Documento nuevo"
                                    } else {
                                        "Escena nueva"
                                    },
                                    "file-plus",
                                ))
                                .item(item(Kind::Folder, "Carpeta nueva", "folder-plus"))
                        }),
                )
            })
            .on_click(move |event, w, cx| {
                _ = pick.update(cx, |s, cx| {
                    s.select(id, w, cx);
                    if s.panels(w, cx).drawer.is_some() {
                        s.dismiss_drawer(w, cx);
                    } else if event.click_count() == 1 {
                        s.binder.focus.focus(w, cx);
                    }
                });
            })
            .when(!id.is_root(), |e| {
                e.on_drag(Drag::from(node), |data, _, _, cx| cx.new(|_| data.clone()))
            })
            .drag_over::<Drag>(|el, _, _, cx| {
                el.bg(cx.theme().sidebar_accent)
                    .border_1()
                    .border_color(cx.theme().primary)
            })
            .on_drop(move |src: &Drag, w, cx| {
                _ = drop.update(cx, |s, cx| s.drop_item(src.id, id, w, cx));
            })
            .context_menu(move |menu, w, cx| match context.upgrade() {
                Some(owner) => Self::item_menu(&owner, id, fit_menu(menu, w), cx),
                _ => menu,
            });
        div()
            .w_full()
            .h(rems(row_height(
                content_size(w).height / w.rem_size(),
                this.binder.rows.len(),
            )))
            .pl(rems(indentation(depth, compact)))
            .pr(rems(if compact { 0.45 } else { 0.9 }))
            .pb(rems(0.13))
            .pt(rems(if research { 0.41 } else { 0.13 }))
            .child(visual)
            .into_any_element()
    }
    pub(super) fn tree(&self, w: &Window, cx: &Context<Self>) -> AnyElement {
        let owner = cx.entity();
        let p = self.book.read(cx).project();
        let t = cx.theme();
        let goal = p.goal() as usize;
        let summary = word_progress(p.words(), goal);
        let hint = if goal == 0 {
            "Fijar una meta de palabras para el manuscrito".to_owned()
        } else {
            format!("Meta del manuscrito · {summary}")
        };
        let short = content_size(w).height / w.rem_size() < 32.;
        let settings_here = self.panels(w, cx).bar_width == 0.;
        v_flex()
            .h_full()
            .w_full()
            .flex_none()
            .bg(t.sidebar)
            .pt(rems(if short { 0.6 } else { 2.42 }))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .id("tree")
                    .key_context("Binder")
                    .track_focus(&self.binder.focus)
                    .role(Role::Tree)
                    .aria_label("Índice del proyecto")
                    .on_key_down(cx.listener(Self::tree_key))
                    .child(
                        uniform_list("tree-rows", self.binder.rows.len(), move |range, w, cx| {
                            range
                                .map(|ix| Self::tree_row(&owner, ix, w, cx))
                                .collect::<Vec<_>>()
                        })
                        .track_scroll(&self.binder.scroll)
                        .size_full(),
                    ),
            )
            .child(
                h_flex()
                    .h(rems(if short { 2.8 } else { 3.42 }))
                    .flex_none()
                    .px_4()
                    .gap_1()
                    .when(settings_here, |v| v.child(self.settings_button(false, cx)))
                    .child(
                        Button::new("book-goal")
                            .ghost()
                            .flex_1()
                            .min_w_0()
                            .px_2()
                            .h(rems(if short { 2.25 } else { 2.8 }))
                            .tooltip(hint.clone())
                            .accessibility_label(hint)
                            .child(
                                v_flex()
                                    .w_full()
                                    .min_w_0()
                                    .gap_1p5()
                                    .child(
                                        h_flex()
                                            .w_full()
                                            .gap_2()
                                            .text_size(tiny())
                                            .text_color(t.muted_foreground)
                                            .child(icon("target").flex_none().size_4())
                                            .child(div().min_w_0().truncate().child(
                                                if goal == 0 {
                                                    "Fijar meta de palabras".to_owned()
                                                } else {
                                                    summary
                                                },
                                            )),
                                    )
                                    .when(goal > 0, |v| {
                                        v.child(meter(p.words() as f32 / goal as f32, cx))
                                    }),
                            )
                            .on_click(cx.listener(|s, _, w, cx| s.prompt(Field::BookGoal, w, cx))),
                    ),
            )
            .into_any_element()
    }
}
pub(super) fn status_dot(status: Status, cx: &App) -> impl IntoElement {
    div()
        .size(rems(0.43))
        .flex_none()
        .rounded_full()
        .bg(theme::status(status, cx))
}
pub(super) fn meter(fraction: f32, cx: &App) -> impl IntoElement {
    div()
        .w_full()
        .h(rems(0.32))
        .rounded_full()
        .bg(cx.theme().primary.opacity(0.14))
        .child(
            div()
                .h_full()
                .rounded_full()
                .bg(cx.theme().primary)
                .w(relative(fraction.clamp(0., 1.))),
        )
}

#[cfg(test)]
mod tests {
    use super::{indentation, row_height};

    #[test]
    fn a_deep_tree_always_leaves_room_for_the_scene_title() {
        for compact in [false, true] {
            assert!(indentation(2, compact) > indentation(1, compact));
            assert_eq!(indentation(100, compact), indentation(7, compact));
        }
        assert!(indentation(100, true) + 1.26 + 1.06 < 7.);
        assert!(indentation(100, false) + 1.26 + 1.06 < 9.);
        assert!(row_height(16., 11) < row_height(58., 11));
        assert!(row_height(58., 19) * 19. < 48.5);
        assert_eq!(row_height(58., 1_000), 2.14);
    }
}
