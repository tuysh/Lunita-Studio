//! Three views, a single ordered project and a single current document.
use super::{
    Studio,
    binder::{Drag, Movement, status_dot},
    forms::Field,
};
use crate::{theme, widgets::*};
use gpui_kit::{
    AnyElement, App, Entity, FocusHandle, Focusable, FontWeight, KeyDownEvent, Role,
    ScrollStrategy, TestSupportExt as _, UniformListScrollHandle, Window,
    component::{ActiveTheme, h_flex, menu::ContextMenuExt, v_flex},
    div,
    prelude::*,
    rems, uniform_list,
};
use lunita_application::Workspace;
use lunita_domain::{Id, Kind, Node};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Mode {
    #[default]
    Write,
    Cards,
    Outline,
}
impl Mode {
    pub(super) const ALL: [(Self, &'static str, &'static str); 3] = [
        (Self::Write, "pen-line", "Escribir"),
        (Self::Cards, "layout-grid", "Fichas"),
        (Self::Outline, "list", "Esquema"),
    ];
}
// Keep the title and synopsis of a selected card visible together, even
// when a large UI scale leaves only one row of cards on screen.
#[derive(Clone, Copy, PartialEq)]
struct CardLayout {
    compact: bool,
    row: f32,
    lines: usize,
}

impl CardLayout {
    fn fit(height: f32) -> Self {
        let compact = height < 24.;
        let header = title_height(height);
        let row = if compact {
            (height - header - 2.75 - 1.).clamp(7.9, 14.)
        } else {
            15.3
        };
        let lines = ((row - 6.55) / 1.3).floor().clamp(1., 4.) as usize;
        Self {
            compact,
            row,
            lines,
        }
    }
}

pub(super) struct Plan {
    pub(super) mode: Mode,
    pub(super) focus: FocusHandle,
    pub(super) transition: u64,
    scroll: UniformListScrollHandle,
    rows: Vec<(Id, usize)>,
    rows_for: Option<(Mode, Id, u64)>,
    root: Id,
    columns: usize,
    layout: CardLayout,
}
impl Plan {
    pub(super) fn new(cx: &App) -> Self {
        Self {
            mode: Mode::Write,
            focus: cx.focus_handle().tab_stop(true),
            scroll: UniformListScrollHandle::new(),
            rows: vec![],
            rows_for: None,
            root: Id::MANUSCRIPT,
            columns: 1,
            layout: CardLayout::fit(40.),
            transition: 0,
        }
    }
    pub(super) fn refresh(&mut self, b: &Workspace) {
        if self.mode == Mode::Write {
            return;
        }
        let p = b.project();
        let id = b.selected();
        self.root = p.root(id).unwrap_or(Id::MANUSCRIPT);
        let key = (self.mode, self.root, b.revision());
        if self.rows_for != Some(key) {
            self.rows = p.rows(self.root, |_| true);
            self.rows.retain(|(id, _)| {
                !id.is_root() && (self.mode == Mode::Outline || !p.node(*id).unwrap().is_folder())
            });
            self.rows_for = Some(key);
        }
        self.reveal(b);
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
        self.scroll
            .scroll_to_item(index / self.columns, ScrollStrategy::Nearest);
    }
    pub(super) fn resize(&mut self, width: f32, height: f32, b: &Workspace) {
        if self.mode == Mode::Write {
            return;
        }
        let layout = CardLayout::fit(height);
        let n = if self.mode == Mode::Cards {
            (width / 16.2).floor().clamp(1., 6.) as usize
        } else {
            1
        };
        if n != self.columns || self.layout != layout {
            self.columns = n;
            self.layout = layout;
            self.reveal(b);
        }
    }
}

impl Studio {
    pub(super) fn mode(&mut self, mode: Mode, w: &mut Window, cx: &mut Context<Self>) {
        if self.plan.mode != mode || self.focus_mode {
            self.plan.transition += 1;
        }
        self.focus_mode = false;
        self.force_panel = false;
        self.plan.mode = mode;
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
        } else {
            let n = self.plan.columns;
            let rows = &self.plan.rows;
            let i = rows
                .iter()
                .position(|(key, _)| *key == id)
                .unwrap_or_default();
            let next = match key {
                "left" => i.checked_sub(1),
                "right" => Some(i + 1),
                "up" => i.checked_sub(n),
                "down" => Some(i + n),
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
    fn card(node: &Node, index: usize, layout: CardLayout, cx: &App) -> AnyElement {
        let t = cx.theme();
        let d = &node.details;
        let color = theme::status(d.status, cx);
        let empty = d.synopsis.trim().is_empty();
        let summary = if empty {
            "Sin sinopsis".to_owned()
        } else {
            d.synopsis.chars().take(320).collect()
        };
        v_flex()
            .size_full()
            .when(layout.compact, |card| card.gap_0p5().p_2())
            .when(!layout.compact, |card| card.gap_2().p_4())
            .overflow_hidden()
            .child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .text_size(tiny())
                    .text_color(t.muted_foreground)
                    .child(format!("{:02}", index + 1))
                    .child(div().flex_1())
                    .child(
                        h_flex()
                            .rounded_md()
                            .px_2()
                            .py_0p5()
                            .gap_1p5()
                            .bg(color.opacity(0.12))
                            .text_color(t.sidebar_foreground)
                            .child(status_dot(d.status, cx))
                            .child(d.status.label()),
                    ),
            )
            .child(
                div()
                    .truncate()
                    .font_family(theme::PROSE)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(rems(if layout.compact { 1.1 } else { 1.27 }))
                    .when(layout.compact, |d| d.line_height(rems(1.4)))
                    .child(node.title.clone()),
            )
            .child(
                div()
                    .text_size(rems(0.84))
                    .line_height(rems(1.3))
                    .line_clamp(layout.lines)
                    .when(layout.lines == 1, |d| d.truncate())
                    .text_color(if empty {
                        t.muted_foreground
                    } else {
                        t.sidebar_foreground
                    })
                    .child(summary),
            )
            .child(div().flex_1())
            .child(
                h_flex()
                    .w_full()
                    .text_size(tiny())
                    .gap_2()
                    .when(!d.label.is_empty(), |row| {
                        row.child(
                            h_flex()
                                .min_w_0()
                                .gap_1()
                                .text_color(t.primary)
                                .child(icon("tag").size_3p5())
                                .child(div().min_w_0().truncate().child(d.label.clone())),
                        )
                    })
                    .child(div().flex_1())
                    .child(
                        div()
                            .flex_none()
                            .text_color(t.muted_foreground)
                            .child(format!("{} pal.", number(node.words))),
                    ),
            )
            .into_any_element()
    }

    fn table_line(node: Option<(&Node, usize)>, width: f32, cx: &App) -> AnyElement {
        let t = cx.theme();
        let wide = width > 48.;
        let label = width > 39.;
        let goal = width > 33.;
        let head = node.is_none();
        let mut row = h_flex()
            .size_full()
            .px_4()
            .gap_3()
            .text_size(rems(0.81))
            .text_color(t.sidebar_foreground);
        if let Some((node, depth)) = node {
            let d = &node.details;
            let group = node.is_folder();
            row = row.child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_2()
                    .pl(rems(depth.saturating_sub(1).min(5) as f32 * 0.82))
                    .text_color(t.foreground)
                    .when(group, |e| e.font_weight(FontWeight::SEMIBOLD))
                    .child(
                        icon(if group { "folder" } else { "file-text" })
                            .text_color(t.muted_foreground),
                    )
                    .child(div().min_w_0().truncate().child(node.title.clone())),
            );
            if wide {
                row = row.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(t.muted_foreground)
                        .truncate()
                        .child(d.synopsis.chars().take(128).collect::<String>()),
                );
            }
        } else {
            row = row
                .text_color(t.muted_foreground)
                .font_weight(FontWeight::MEDIUM)
                .text_size(tiny())
                .child(div().flex_1().child("Título"))
                .when(wide, |r| r.child(div().flex_1().child("Sinopsis")));
        }
        let value = |width: f32| div().w(rems(width)).flex_none().truncate();
        let words = |n: usize| if n == 0 { "—".to_owned() } else { number(n) };
        row.when(label, |row| {
            row.child(value(6.4).when(!head, |e| e.text_color(t.primary)).child(
                node.map_or_else(|| "Etiqueta".to_owned(), |(n, _)| n.details.label.clone()),
            ))
        })
        .when(width > 25., |row| {
            row.child(
                h_flex()
                    .w(rems(7.1))
                    .flex_none()
                    .gap_2()
                    .when_some(node, |v, (n, _)| v.child(status_dot(n.details.status, cx)))
                    .child(node.map_or("Estado", |(n, _)| n.details.status.label())),
            )
        })
        .child(
            value(4.5)
                .text_right()
                .child(node.map_or_else(|| "Palabras".into(), |(n, _)| words(n.words))),
        )
        .when(goal, |row| {
            row.child(
                value(3.8).text_right().child(
                    node.map_or_else(|| "Meta".into(), |(n, _)| words(n.details.goal as usize)),
                ),
            )
        })
        .into_any_element()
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
                    .shadow_sm()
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
                    .when(selected, |e| e.bg(t.sidebar_accent))
                    .when(!selected, |e| e.hover(|d| d.bg(t.list_hover)))
            })
            .child(if cards {
                Self::card(node, ix, s.plan.layout, cx)
            } else {
                Self::table_line(Some((node, depth)), width, cx)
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
            .context_menu(move |m, _, cx| match menu.upgrade() {
                Some(owner) => Self::item_menu(&owner, id, m, cx),
                _ => m,
            });
        div()
            .h_full()
            .flex_1()
            .min_w_0()
            .when(cards && s.plan.layout.compact, |e| e.p_1())
            .when(cards && !s.plan.layout.compact, |e| e.p_2())
            .child(item)
            .into_any_element()
    }

    pub(super) fn planner(&self, width: f32, cx: &Context<Self>) -> AnyElement {
        let t = cx.theme();
        let owner = cx.entity();
        let cards = self.plan.mode == Mode::Cards;
        let n = self.plan.columns;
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
        let subtitle = match (cards, count) {
            (true, 1) => "1 escena".to_owned(),
            (false, 1) => "1 elemento".to_owned(),
            (true, _) => format!("{} escenas", number(count)),
            (false, _) => format!("{} elementos", number(count)),
        };
        v_flex()
            .size_full()
            .id("plan")
            .key_context("Plan")
            .track_focus(&self.plan.focus)
            .on_key_down(cx.listener(Self::plan_key))
            .child(
                h_flex()
                    .h(rems(if layout.compact { 2.75 } else { 3.5 }))
                    .px_5()
                    .gap_3()
                    .flex_none()
                    .border_b_1()
                    .border_color(t.border)
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(tiny())
                            .text_color(t.muted_foreground)
                            .child(subtitle),
                    )
                    .child(div().flex_1())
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
                        .child(Self::table_line(None, width, cx)),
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
                        v.bg(t.sidebar.opacity(0.54)).p(rems(if layout.compact {
                            0.5
                        } else {
                            0.75
                        }))
                    })
                    .child(
                        uniform_list("plan-rows", count.div_ceil(n), move |range, _, cx| {
                            range
                                .map(|i| {
                                    let mut row = h_flex().w_full().h(rems(if cards {
                                        layout.row
                                    } else {
                                        2.85
                                    }));
                                    for index in i * n..(i + 1) * n {
                                        row = if index < count {
                                            row.child(Self::plan_item(&owner, index, width, cx))
                                        } else {
                                            row.child(div().flex_1())
                                        };
                                    }
                                    row
                                })
                                .collect::<Vec<_>>()
                        })
                        .track_scroll(&self.plan.scroll)
                        .size_full(),
                    ),
            )
            .into_any_element()
    }
}
