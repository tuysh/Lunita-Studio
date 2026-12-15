//! The tree keeps expansion and view position separate from the manuscript.
use super::{Studio, forms::Field};
use crate::{theme, widgets::*};
use gpui_kit::{
    AnyElement, App, Entity, FocusHandle, FontWeight, KeyDownEvent, Role, ScrollStrategy,
    TestSupportExt as _, UniformListScrollHandle, Window,
    component::{
        ActiveTheme, h_flex,
        menu::{ContextMenuExt, PopupMenu, PopupMenuItem},
        v_flex,
    },
    div, img,
    prelude::*,
    relative, rems, uniform_list,
};
use lunita_application::{Result, Workspace};
use lunita_domain::{Id, Kind, Location, Project, Status};
use std::collections::BTreeSet;

const ROW_HEIGHT: f32 = 2.23;
const HEADER_HEIGHT: f32 = 3.;
const GOAL_HEIGHT: f32 = 6.4;

/// Decide using the visible row count, independent of the scroll offset.
/// Never reserve illustration space at the expense of a project row.
#[derive(Debug, PartialEq)]
struct TreeFooter {
    compact: bool,
    coast: Option<f32>,
}

impl TreeFooter {
    fn fit(rows: usize, height: f32, width: f32, banner: bool) -> Self {
        let remaining = height - title_height(height) - HEADER_HEIGHT - ROW_HEIGHT * rows as f32;
        let spare = remaining - GOAL_HEIGHT;
        let art = width * 250. / 560.;
        Self {
            compact: spare < 0. || banner || width < 14.,
            coast: (!banner && spare >= art).then_some(art),
        }
    }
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
                .unwrap_or(&[Id::MANUSCRIPT, Id::RESEARCH])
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
    pub(super) title: String,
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
            .child(icon("file-text"))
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
        let symbol = match id {
            Id::MANUSCRIPT => "book-open",
            Id::RESEARCH => "library-big",
            Id::TRASH => "trash",
            _ if folder && open => "folder-open",
            _ if folder => "folder",
            _ => "file-text",
        };
        let toggle = owner.downgrade();
        let pick = owner.downgrade();
        let drop = owner.downgrade();
        let context = owner.downgrade();
        let t = cx.theme();
        let ink = if active {
            t.sidebar_accent_foreground
        } else if id.is_root() {
            t.foreground
        } else {
            t.sidebar_foreground
        };
        let control = div()
            .id(("expand", id.get()))
            .size_4()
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
                        .size_3p5(),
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
            } else {
                format!("{} · {}", node.title, node.details.status.label())
            })
            .aria_selected(active)
            .when(folder, |el| el.aria_expanded(open))
            .test_support()
            .w_full()
            .h_full()
            .pl(rems(0.25 + 0.91 * depth.min(6) as f32))
            .pr_2()
            .gap_1p5()
            .rounded_md()
            .cursor_pointer()
            .text_size(rems(0.84))
            .text_color(ink)
            .when(id.is_root(), |e| e.font_weight(FontWeight::SEMIBOLD))
            .when(active && !id.is_root(), |e| {
                e.font_weight(FontWeight::MEDIUM)
            })
            .when(active, |e| e.bg(t.sidebar_accent))
            .when(active && focused, |e| e.border_1().border_color(t.ring))
            .when(!active, |e| e.hover(|el| el.bg(t.list_hover)))
            .child(control)
            .child(icon(symbol).text_color(if active || id == Id::MANUSCRIPT {
                t.primary
            } else {
                t.muted_foreground
            }))
            .child(
                div()
                    .pl_0p5()
                    .flex_1()
                    .min_w_0()
                    .truncate()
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
            .when(!folder && node.details.status != Status::Idea, |e| {
                e.child(status_dot(node.details.status, cx))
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
                e.on_drag(
                    Drag {
                        id,
                        title: node.title.clone(),
                    },
                    |data, _, _, cx| cx.new(|_| data.clone()),
                )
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
            .h(rems(ROW_HEIGHT))
            .px_2()
            .py(rems(0.07))
            .child(visual)
            .into_any_element()
    }
    pub(super) fn tree(&self, w: &Window, cx: &Context<Self>) -> AnyElement {
        let owner = cx.entity();
        let p = self.book.read(cx).project();
        let t = cx.theme();
        let width = self.prefs.left_width;
        let footer = TreeFooter::fit(
            self.binder.rows.len(),
            content_size(w).height / w.rem_size(),
            width,
            self.notice.is_some()
                || matches!(
                    self.book.read(cx).state(),
                    lunita_application::SaveState::Error(_)
                ),
        );
        let words = p.words();
        let goal = p.goal();
        let progress = words as f32 / (goal.max(1) as f32);
        let summary = word_progress(words, goal as usize);
        v_flex()
            .h_full()
            .w_full()
            .flex_none()
            .bg(t.sidebar)
            .border_r_1()
            .border_color(t.border)
            .child(
                h_flex()
                    .h(rems(HEADER_HEIGHT))
                    .flex_none()
                    .px_3()
                    .gap_0p5()
                    .child(
                        div()
                            .pl_2()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Proyecto"),
                    )
                    .child(div().flex_1())
                    .child(
                        tool("add-dir", "folder-plus", self.tip(super::NewFolder))
                            .on_click(cx.listener(|s, _, w, cx| s.add_here(Kind::Folder, w, cx))),
                    )
                    .child(
                        tool("add-text", "plus", self.tip(super::NewScene))
                            .on_click(cx.listener(|s, _, w, cx| s.add_here(Kind::Text, w, cx))),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .id("tree")
                    .key_context("Binder")
                    .track_focus(&self.binder.focus)
                    .role(Role::Tree)
                    .aria_label("Árbol del proyecto")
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
            .when(footer.compact, |v| {
                v.child(
                    v_flex()
                        .id("book-goal")
                        .test_support()
                        .role(Role::Button)
                        .aria_label(format!("Meta del manuscrito · {summary}"))
                        .flex_none()
                        .mx_2()
                        .my_1()
                        .p_2()
                        .gap_1p5()
                        .rounded_md()
                        .cursor_pointer()
                        .hover(|e| e.bg(t.list_hover))
                        .child(
                            h_flex()
                                .gap_2()
                                .text_size(tiny())
                                .text_color(t.sidebar_foreground)
                                .child(icon("target").flex_none().text_color(t.primary))
                                .child(div().min_w_0().truncate().child(summary.clone())),
                        )
                        .when(goal > 0, |e| e.child(meter(progress, cx)))
                        .on_click(cx.listener(|s, _, w, cx| s.prompt(Field::BookGoal, w, cx))),
                )
            })
            .when(!footer.compact, |v| {
                v.child(
                    v_flex()
                        .id("book-goal")
                        .test_support()
                        .flex_none()
                        .mx_3()
                        .my_2()
                        .p_2()
                        .rounded_md()
                        .gap_2()
                        .role(Role::Button)
                        .aria_label(format!("Meta del manuscrito · {summary}"))
                        .cursor_pointer()
                        .hover(|e| e.bg(t.list_hover))
                        .child(
                            h_flex()
                                .gap_2()
                                .text_size(rems(0.81))
                                .font_weight(FontWeight::MEDIUM)
                                .child(icon("target").text_color(t.primary))
                                .child("Meta del manuscrito")
                                .child(div().flex_1())
                                .when(goal > 0 && width > 15. && progress < 10., |e| {
                                    e.child(div().text_color(t.primary).text_size(tiny()).child(
                                        format!("{} %", number((100. * progress).round() as usize)),
                                    ))
                                }),
                        )
                        .when(goal > 0, |e| e.child(meter(progress, cx)))
                        .child(
                            div()
                                .text_size(tiny())
                                .text_color(t.muted_foreground)
                                .truncate()
                                .child(summary),
                        )
                        .on_click(cx.listener(|s, _, w, cx| s.prompt(Field::BookGoal, w, cx))),
                )
            })
            .when_some(footer.coast, |v, art| {
                v.child(
                    div()
                        .id("sidebar-art")
                        .test_support()
                        .flex_none()
                        .w_full()
                        .h(rems(art))
                        .child(img("coast.svg").size_full()),
                )
            })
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
    use super::TreeFooter;

    #[test]
    fn coast_yields_to_expanded_folders_before_the_goal_shrinks() {
        let fit = |n| TreeFooter::fit(n, 58., 16., false);
        assert!(fit(15).coast.is_some());
        assert_eq!(
            fit(18),
            TreeFooter {
                compact: false,
                coast: None
            }
        );
        assert_eq!(
            fit(40),
            TreeFooter {
                compact: true,
                coast: None
            }
        );
        assert!(TreeFooter::fit(15, 46., 16., false).coast.is_none());
        assert!(TreeFooter::fit(15, 58., 16., true).coast.is_none());
    }
}
