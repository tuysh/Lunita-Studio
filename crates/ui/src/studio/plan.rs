//! Four views, a single ordered project and a single current document.
use super::{
    Studio,
    binder::{Drag, Movement, status_dot},
    forms::Field,
};
use crate::widgets::*;
use gpui_kit::{
    AnyElement, App, Entity, FocusHandle, Focusable, FontWeight, KeyDownEvent, Role,
    ScrollStrategy, TestSupportExt as _, UniformListScrollHandle, Window,
    component::{ActiveTheme, h_flex, menu::ContextMenuExt, v_flex},
    div,
    prelude::*,
    rems, uniform_list,
};
use lunita_application::Workspace;
use lunita_domain::{Id, Kind};
use std::collections::BTreeSet;

mod cards;
use cards::{Board, CardLayout};
mod outline;

fn scene_count(count: usize) -> String {
    if count == 1 {
        "1 escena".to_owned()
    } else {
        format!("{} escenas", number(count))
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Mode {
    #[default]
    Write,
    Cards,
    Outline,
    Atlas,
}
impl Mode {
    pub(super) fn label(self) -> &'static str {
        Self::ALL
            .into_iter()
            .find(|(m, _, _)| *m == self)
            .unwrap()
            .2
    }
    pub(super) const ALL: [(Self, &'static str, &'static str); 4] = [
        (Self::Write, "pen-tool", "Escribir"),
        (Self::Cards, "layout-grid", "Fichas"),
        (Self::Outline, "list-tree", "Esquema"),
        (Self::Atlas, "map", "Atlas"),
    ];
}
pub(super) struct Plan {
    pub(super) mode: Mode,
    pub(super) focus: FocusHandle,
    pub(super) transition: u64,
    scroll: UniformListScrollHandle,
    rows: Vec<(Id, usize)>,
    folded: BTreeSet<Id>,
    fold_all: Option<bool>,
    rows_for: Option<(Mode, Id, u64)>,
    root: Id,
    board: Board,
    layout: CardLayout,
}
impl Plan {
    pub(super) fn new(cx: &App) -> Self {
        Self {
            mode: Mode::Write,
            focus: cx.focus_handle().tab_stop(true),
            scroll: UniformListScrollHandle::new(),
            rows: vec![],
            folded: BTreeSet::new(),
            fold_all: None,
            rows_for: None,
            root: Id::MANUSCRIPT,
            board: Board::new(),
            layout: CardLayout::fit(40.),
            transition: 0,
        }
    }
    pub(super) fn refresh(&mut self, b: &Workspace) {
        if matches!(self.mode, Mode::Write | Mode::Atlas) {
            return;
        }
        let p = b.project();
        let id = b.selected();
        self.root = p.root(id).unwrap_or(Id::MANUSCRIPT);
        if self.mode == Mode::Outline && !self.folded.is_empty() {
            for parent in p.ancestors(id) {
                if self.folded.remove(&parent) {
                    self.rows_for = None;
                }
            }
        }
        self.rebuild(b);
        self.reveal(b);
    }
    fn rebuild(&mut self, b: &Workspace) {
        let p = b.project();
        let key = (self.mode, self.root, b.tree_revision());
        if self.rows_for != Some(key) {
            self.rows = p.rows(self.root, |id| {
                self.mode == Mode::Cards || !self.folded.contains(&id)
            });
            self.rows.retain(|(id, _)| {
                !id.is_root() && (self.mode == Mode::Outline || !p.node(*id).unwrap().is_folder())
            });
            self.board.invalidate();
            self.fold_all = None;
            if self.mode == Mode::Outline {
                for (id, _) in &self.rows {
                    if !p.node(*id).unwrap().children.is_empty() {
                        let open = !self.folded.contains(id);
                        self.fold_all = Some(open);
                        if open {
                            break;
                        }
                    }
                }
            }
            self.rows_for = Some(key);
        }
    }
    fn reveal(&self, b: &Workspace) {
        let id = b.selected();
        let index = self
            .rows
            .iter()
            .position(|(key, _)| *key == id)
            .or_else(|| {
                self.rows
                    .iter()
                    .position(|(key, _)| b.project().ancestors(*key).contains(&id))
            })
            .unwrap_or_default();
        if self.mode == Mode::Cards {
            self.board.reveal(index, self.layout);
        } else {
            self.scroll.scroll_to_item(index, ScrollStrategy::Nearest);
        }
    }
    pub(super) fn resize(&mut self, width: f32, height: f32, rem: gpui_kit::Pixels, b: &Workspace) {
        if matches!(self.mode, Mode::Write | Mode::Atlas) {
            return;
        }
        if self.rows_for != Some((self.mode, self.root, b.tree_revision())) {
            self.refresh(b);
        }
        let layout = CardLayout::fit(height);
        if self.mode == Mode::Cards {
            self.reflow(width, layout, rem, b);
        } else if self.layout != layout {
            self.layout = layout;
            self.reveal(b);
        }
    }
}

impl Studio {
    // Only explicit view navigation leaves the bin. Internal mode changes
    // (e.g. a search hit in a read-only preview) must keep the selection.
    pub(super) fn open_view(&mut self, mode: Mode, w: &mut Window, cx: &mut Context<Self>) {
        if self.in_trash(cx) {
            self.select(self.project_return_target(cx), w, cx);
        }
        self.mode(mode, w, cx);
    }

    pub(super) fn mode(&mut self, mode: Mode, w: &mut Window, cx: &mut Context<Self>) {
        if self.in_trash(cx) {
            return;
        }
        self.end_review(cx);
        if self.plan.mode != mode || self.focus_mode {
            self.plan.transition += 1;
        }
        self.focus_mode = false;
        self.force_panel = false;
        self.plan.mode = mode;
        if mode == Mode::Atlas {
            self.show_atlas(w, cx);
        } else {
            self.atlas = None;
        }
        if mode == Mode::Write {
            self.load_selected(w, cx);
            self.editor.focus_handle(cx).focus(w, cx);
        } else {
            self.split_on_load = false;
            self.plan.refresh(self.book.read(cx));
            self.plan.focus.focus(w, cx);
        }
        cx.notify();
    }
    fn plan_key(&mut self, event: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let m = event.keystroke.modifiers;
        if m.alt || m.platform {
            return;
        }
        let id = self.book.read(cx).selected();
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
            self.plan.focus.focus(w, cx);
        } else if self.plan.mode == Mode::Outline && matches!(key, "left" | "right") {
            self.outline_arrow(id, key == "right", w, cx);
        } else {
            let rows = &self.plan.rows;
            let i = rows
                .iter()
                .position(|(key, _)| *key == id)
                .unwrap_or_default();
            let next = match key {
                "left" => i.checked_sub(1),
                "right" => Some(i + 1),
                "up" | "down" if self.plan.mode == Mode::Cards => {
                    self.plan.board.vertical(i, key == "down")
                }
                "up" => i.checked_sub(1),
                "down" => Some(i + 1),
                "home" => Some(0),
                "end" => rows.len().checked_sub(1),
                "enter" => {
                    self.mode(Mode::Write, w, cx);
                    None
                }
                "f2" if !id.is_root() => {
                    self.prompt(Field::Rename(id), w, cx);
                    None
                }
                _ => return,
            };
            if let Some(&(id, _)) = next.and_then(|i| self.plan.rows.get(i)) {
                self.select(id, w, cx);
            }
        }
        cx.stop_propagation();
        cx.notify();
    }
    fn plan_item(owner: &Entity<Self>, ix: usize, width: f32, cx: &App) -> AnyElement {
        let s = owner.read(cx);
        let b = s.book.read(cx);
        let (id, depth) = s.plan.rows[ix];
        let node = b.project().node(id).unwrap();
        let selected = b.selected() == id;
        let t = cx.theme();
        let cards = s.plan.mode == Mode::Cards;
        let open = owner.downgrade();
        let drop = owner.downgrade();
        let menu = owner.downgrade();
        let item = div()
            .id(("plan-item", id.get()))
            .size_full()
            .cursor_pointer()
            .bg(t.background)
            .role(Role::ListBoxOption)
            .aria_label(node.title.clone())
            .aria_selected(selected)
            .test_support()
            .when(cards, |e| {
                e.rounded_lg()
                    .border_1()
                    .border_color(if selected { t.primary } else { t.border })
                    .when(selected, |e| {
                        e.bg(t.background.blend(t.primary.opacity(0.055)))
                    })
                    .when(!selected, |e| {
                        e.hover(|d| d.border_color(t.primary.opacity(0.5)))
                    })
            })
            .when(!cards, |e| {
                e.border_b_1()
                    .border_color(t.border)
                    .when(node.is_folder(), |e| {
                        e.bg(t.sidebar).aria_expanded(!s.plan.folded.contains(&id))
                    })
                    .when(selected, |e| e.bg(t.sidebar_accent))
                    .when(!selected, |e| e.hover(|d| d.bg(t.list_hover)))
            })
            .child(if cards {
                Self::card(node, ix, s.plan.layout, cx)
            } else {
                s.table_line(owner, Some((node, depth)), width, cx)
            })
            .on_click(move |ev, w, cx| {
                _ = open.update(cx, |s, cx| {
                    s.select(id, w, cx);
                    if ev.click_count() > 1 {
                        s.mode(Mode::Write, w, cx);
                    }
                });
            })
            .on_drag(
                Drag {
                    id,
                    title: node.title.clone(),
                },
                |drag, _, _, cx| cx.new(|_| drag.clone()),
            )
            .drag_over::<Drag>(|e, _, _, cx| {
                e.border_1()
                    .border_color(cx.theme().primary)
                    .bg(cx.theme().sidebar_accent)
            })
            .on_drop(move |src: &Drag, w, cx| {
                _ = drop.update(cx, |s, cx| {
                    s.drop_item(src.id, id, w, cx);
                    s.plan.focus.focus(w, cx);
                });
            })
            .context_menu(move |m, w, cx| match menu.upgrade() {
                Some(owner) => Self::item_menu(&owner, id, fit_menu(m, w), cx),
                _ => m,
            });
        div()
            .h_full()
            .flex_1()
            .min_w_0()
            .when(cards && s.plan.layout.compact, |e| e.p_1())
            .when(cards && !s.plan.layout.compact, |e| e.p_1p5())
            .child(item)
            .into_any_element()
    }

    pub(super) fn planner(&self, width: f32, cx: &Context<Self>) -> AnyElement {
        let t = cx.theme();
        let owner = cx.entity();
        let cards = self.plan.mode == Mode::Cards;
        let layout = self.plan.layout;
        let count = self.plan.rows.len();
        let title = self
            .book
            .read(cx)
            .project()
            .node(self.plan.root)
            .unwrap()
            .title
            .clone();
        let section = self
            .book
            .read(cx)
            .section(self.plan.root)
            .unwrap_or_default();
        let subtitle = if width > 36. {
            format!(
                "{}  ·  {}",
                scene_count(section.scenes),
                word_label(section.words)
            )
        } else {
            scene_count(section.scenes)
        };
        v_flex()
            .size_full()
            .id("plan")
            .key_context("Plan")
            .track_focus(&self.plan.focus)
            .on_key_down(cx.listener(Self::plan_key))
            .child(
                h_flex()
                    .h(rems(layout.toolbar))
                    .px(rems(if width < 28. { 0.7 } else { 1.25 }))
                    .gap(rems(if width < 28. { 0.25 } else { 0.75 }))
                    .flex_none()
                    .border_b_1()
                    .border_color(t.border)
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_family(crate::theme::PROSE)
                            .text_size(rems(if layout.compact { 1.13 } else { 1.38 }))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(tiny())
                            .text_color(t.muted_foreground)
                            .child(subtitle),
                    )
                    .child(div().flex_1())
                    .when_some(self.plan.fold_all, |row, close| {
                        let (symbol, title) = if close {
                            ("chevrons-down-up", "Plegar todas las carpetas")
                        } else {
                            ("chevrons-up-down", "Desplegar todas las carpetas")
                        };
                        row.child(
                            tool("fold-all", symbol, title)
                                .on_click(cx.listener(move |s, _, w, cx| s.fold_all(close, w, cx))),
                        )
                    })
                    .child(
                        tool("edit", "square-pen", "Escribir · Intro")
                            .on_click(cx.listener(|s, _, w, cx| s.mode(Mode::Write, w, cx))),
                    )
                    .when(self.plan.root != Id::TRASH, |r| {
                        r.child(
                            tool("add", "plus", self.tip(super::NewScene))
                                .on_click(cx.listener(|s, _, w, cx| s.add_here(Kind::Text, w, cx))),
                        )
                    }),
            )
            .when(!cards, |v| {
                v.child(
                    div()
                        .h_9()
                        .flex_none()
                        .bg(t.sidebar)
                        .border_b_1()
                        .border_color(t.border)
                        .child(self.table_line(&owner, None, width, cx)),
                )
            })
            .when(count == 0, |v| {
                v.child(div().p_6().text_sm().text_color(t.muted_foreground).child(
                    if self.plan.root == Id::TRASH {
                        "La papelera está vacía."
                    } else {
                        "Añade una escena para empezar."
                    },
                ))
            })
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .id("planning-list")
                    .test_support()
                    .role(Role::ListBox)
                    .aria_label(if cards {
                        "Fichas de escenas"
                    } else {
                        "Esquema"
                    })
                    .when(cards, |v| {
                        v.bg(t.sidebar.opacity(0.62)).p(rems(layout.padding))
                    })
                    .child(if cards {
                        self.card_rows(owner, width)
                    } else {
                        uniform_list("plan-rows", count, move |range, _, cx| {
                            range
                                .map(|i| {
                                    h_flex()
                                        .w_full()
                                        .h(rems(3.35))
                                        .child(Self::plan_item(&owner, i, width, cx))
                                })
                                .collect::<Vec<_>>()
                        })
                        .track_scroll(&self.plan.scroll)
                        .size_full()
                        .into_any_element()
                    }),
            )
            .into_any_element()
    }
}
