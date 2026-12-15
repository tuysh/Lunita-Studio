//! A group starts on a new row, without reordering interleaved scenes or
//! building a widget for every scene in the book.
use super::{Plan, Studio, scene_count, status_dot};
use crate::{studio::selection::word_label, theme, widgets::*};
use gpui_kit::{
    AnyElement, App, Entity, FontWeight, ListAlignment, ListOffset, ListState, Pixels, Role,
    TestSupportExt as _,
    component::{ActiveTheme, h_flex, v_flex},
    div, list,
    prelude::*,
    px, rems,
};
use lunita_application::Workspace;
use lunita_domain::{Id, Node, Project};
use std::ops::Range;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct CardLayout {
    pub(super) compact: bool,
    pub(super) padding: f32,
    pub(super) toolbar: f32,
    height: f32,
    row: f32,
    header: f32,
    lines: usize,
}

impl CardLayout {
    pub(super) fn fit(height: f32) -> Self {
        let compact = height < 24.;
        let padding = if compact { 0.35 } else { 0.75 };
        let toolbar = if compact { 2.75 } else { 3.5 };
        let height = height - title_height(height) - toolbar - 2. * padding;
        let header = if compact { 1.95 } else { 2.3 };
        let row = if compact {
            (height - 0.1).clamp(6.45, 10.5)
        } else {
            ((height - 3. * header) / 4.).clamp(10.55, 13.4)
        };
        let fixed = if compact { 5.45 } else { 6.85 };
        let lines = ((row - fixed) / 1.2).floor().clamp(1., 5.) as usize;
        Self {
            compact,
            padding,
            toolbar,
            row,
            height,
            header,
            lines,
        }
    }
}

#[derive(Debug)]
struct Row {
    cards: Range<usize>,
    heading: Option<(Id, usize)>,
    headings_before: usize,
}

impl Row {
    fn top(&self, index: usize, layout: CardLayout) -> f32 {
        index as f32 * layout.row + self.headings_before as f32 * layout.header
    }

    fn group(p: &Project, items: &[(Id, usize)], columns: usize) -> Vec<Self> {
        let mut rows = Vec::with_capacity(items.len().div_ceil(columns));
        let mut start = 0;
        let mut headings = 0;
        let parent = |i: usize| p.node(items[i].0).unwrap().parent.unwrap();
        while start < items.len() {
            let folder = parent(start);
            let mut end = start + 1;
            while end < items.len() && parent(end) == folder {
                end += 1;
            }
            // A flat book already has the root title in the toolbar.
            let mut heading = (!folder.is_root() || start != 0 || end < items.len())
                .then_some((folder, end - start));
            while start < end {
                let stop = (start + columns).min(end);
                rows.push(Row {
                    cards: start..stop,
                    heading,
                    headings_before: headings,
                });
                headings += usize::from(heading.take().is_some());
                start = stop;
            }
        }
        rows
    }
}

pub(super) struct Board {
    rows: Vec<Row>,
    scroll: ListState,
    columns: usize,
    rem: Pixels,
}

impl Board {
    pub(super) fn new() -> Self {
        Self {
            rows: Vec::new(),
            scroll: ListState::new(0, ListAlignment::Top, px(100.)),
            columns: 0,
            rem: px(16.),
        }
    }

    pub(super) fn invalidate(&mut self) {
        self.columns = 0;
    }

    fn row_index(&self, index: usize) -> usize {
        self.rows.partition_point(|r| r.cards.end <= index)
    }

    pub(super) fn vertical(&self, index: usize, down: bool) -> Option<usize> {
        let here = self.row_index(index);
        let column = index - self.rows.get(here)?.cards.start;
        let next = if down { here + 1 } else { here.checked_sub(1)? };
        let row = &self.rows.get(next)?.cards;
        Some((row.start + column).min(row.end - 1))
    }

    /// Account for section headings even before GPUI has measured distant
    /// rows. Jumping to the end of a long novel must not lay out all its cards.
    pub(super) fn reveal(&self, index: usize, layout: CardLayout) {
        if self.columns == 0 {
            return;
        }
        let ix = self.row_index(index);
        let Some(row) = self.rows.get(ix) else { return };
        let scroll = self.scroll.logical_scroll_top();
        let top = self.rows.get(scroll.item_ix).map_or(0., |r| {
            r.top(scroll.item_ix, layout) + scroll.offset_in_item / self.rem
        });
        let y = row.top(ix, layout);
        let card = y + if row.heading.is_some() {
            layout.header
        } else {
            0.
        };
        let bottom = card + layout.row;
        let next = if card < top {
            y.max(bottom - layout.height)
        } else if bottom > top + layout.height {
            bottom - layout.height
        } else {
            return;
        };
        let first = self.rows[..=ix]
            .iter()
            .enumerate()
            .rev()
            .find(|(i, row)| row.top(*i, layout) <= next)
            .map_or(0, |(i, _)| i);
        self.scroll.scroll_to(ListOffset {
            item_ix: first,
            offset_in_item: self.rem * (next - self.rows[first].top(first, layout)).max(0.),
        });
    }
}

impl Plan {
    pub(super) fn reflow(&mut self, width: f32, layout: CardLayout, rem: Pixels, b: &Workspace) {
        let columns = (width / 16.2).floor().clamp(1., 6.) as usize;
        let board = &mut self.board;
        if board.columns == columns && self.layout == layout && board.rem == rem {
            return;
        }
        if board.columns != columns {
            board.rows = Row::group(b.project(), &self.rows, columns);
            board.columns = columns;
        }
        board.rem = rem;
        self.layout = layout;
        board
            .scroll
            .reset_with_uniform_height(board.rows.len(), rem * layout.row);
        self.reveal(b);
    }
}

impl Studio {
    fn group_header(
        &self,
        parent: Id,
        count: usize,
        first: usize,
        width: f32,
        cx: &App,
    ) -> AnyElement {
        let b = self.book.read(cx);
        let p = b.project();
        let folder = p.node(parent).unwrap();
        let t = cx.theme();
        let mut path = p.ancestors(parent);
        path.retain(|id| !id.is_root());
        let mut section = path
            .iter()
            .rev()
            .filter_map(|id| p.node(*id))
            .map(|n| n.title.as_str())
            .collect::<Vec<_>>();
        section.push(&folder.title);
        let title = section.join("  /  ");
        let totals = b.section(parent).unwrap_or_default();
        let stats = if totals.scenes == count && width > 32. {
            format!("{}  ·  {}", scene_count(count), word_label(totals.words))
        } else {
            scene_count(count)
        };
        h_flex()
            .id(("section", first))
            .role(Role::Heading)
            .aria_level(path.len() + 2)
            .aria_label(format!("{title} · {stats}"))
            .test_support()
            .w_full()
            .h(rems(self.plan.layout.header))
            .px_2()
            .gap_2p5()
            .text_color(t.sidebar_foreground)
            .child(
                icon("folder-open")
                    .flex_none()
                    .text_color(t.muted_foreground),
            )
            .child(
                div()
                    .min_w_0()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis_start()
                    .text_size(rems(0.89))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(div().flex_1().h_px().bg(t.input))
            .child(
                div()
                    .flex_none()
                    .text_size(tiny())
                    .text_color(t.muted_foreground)
                    .child(stats),
            )
            .into_any_element()
    }

    pub(super) fn card_rows(&self, owner: Entity<Self>, width: f32) -> AnyElement {
        let layout = self.plan.layout;
        list(self.plan.board.scroll.clone(), move |index, _, cx| {
            let s = owner.read(cx);
            let board = &s.plan.board;
            let row = &board.rows[index];
            let mut cards = h_flex().w_full().h(rems(layout.row)).flex_none();
            for i in row.cards.clone() {
                cards = cards.child(Self::plan_item(&owner, i, width, cx));
            }
            for _ in row.cards.len()..board.columns {
                cards = cards.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .when(layout.compact, |e| e.p_1())
                        .when(!layout.compact, |e| e.p_1p5()),
                );
            }
            v_flex()
                .w_full()
                .when_some(row.heading, |v, (parent, count)| {
                    v.child(s.group_header(parent, count, row.cards.start, width, cx))
                })
                .child(cards)
                .into_any_element()
        })
        .size_full()
        .into_any_element()
    }

    pub(super) fn card(node: &Node, index: usize, layout: CardLayout, cx: &App) -> AnyElement {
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
            .when(layout.compact, |card| card.gap_0p5().px_2().py_1p5())
            .when(!layout.compact, |card| card.gap_1().px_3().py_2p5())
            .overflow_hidden()
            .child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .text_size(tiny())
                    .text_color(t.muted_foreground)
                    .child(div().font_weight(FontWeight::MEDIUM).child(if index < 9 {
                        format!("0{}", index + 1)
                    } else {
                        number(index + 1)
                    }))
                    .child(div().flex_1())
                    .child(
                        h_flex()
                            .rounded_md()
                            .px_2()
                            .line_height(rems(1.18))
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
                    .text_size(rems(if layout.compact { 1.07 } else { 1.18 }))
                    .line_height(rems(if layout.compact { 1.34 } else { 1.5 }))
                    .child(node.title.clone()),
            )
            .child(
                div()
                    .text_size(rems(0.84))
                    .line_height(rems(1.2))
                    .line_clamp(layout.lines)
                    .text_ellipsis()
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
                                .text_color(theme::tag(cx))
                                .rounded_md()
                                .bg(theme::tag(cx).opacity(0.09))
                                .px_1p5()
                                .line_height(rems(1.16))
                                .child(icon("tag").size_3())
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
}

#[cfg(test)]
mod tests {
    use super::{Board, Row};
    use lunita_domain::{Id, Kind, Project};

    #[test]
    fn direct_and_nested_cards_keep_document_order_at_every_column_count() {
        let mut p = Project::new("Ejemplo").unwrap();
        let root = Id::MANUSCRIPT;
        let intro = p.add(root, Kind::Text, "Prólogo").unwrap();
        let part = p.add(root, Kind::Folder, "Parte I").unwrap();
        let a = p.add(part, Kind::Text, "A").unwrap();
        let b = p.add(part, Kind::Text, "B").unwrap();
        let nested = p.add(part, Kind::Folder, "Capítulo 1").unwrap();
        let c = p.add(nested, Kind::Text, "C").unwrap();
        let d = p.add(part, Kind::Text, "D").unwrap();
        let end = p.add(root, Kind::Text, "Epílogo").unwrap();
        let cards = [(intro, 1), (a, 2), (b, 2), (c, 3), (d, 2), (end, 1)];
        for columns in 1..=6 {
            let rows = Row::group(&p, &cards, columns);
            let sections = rows
                .iter()
                .filter_map(|row| row.heading)
                .collect::<Vec<_>>();
            assert_eq!(
                sections,
                [(root, 1), (part, 2), (nested, 1), (part, 1), (root, 1)]
            );
            let indices = rows
                .iter()
                .flat_map(|row| row.cards.clone())
                .collect::<Vec<_>>();
            assert_eq!(indices, [0, 1, 2, 3, 4, 5]);
            assert!(rows.iter().all(|row| row.cards.len() <= columns));
        }
        let mut board = Board::new();
        board.rows = Row::group(&p, &cards, 3);
        assert_eq!(board.vertical(0, false), None);
        assert_eq!(board.vertical(2, true), Some(3));
        assert_eq!(board.vertical(3, false), Some(1));
        assert_eq!(board.vertical(5, true), None);
        assert!(Row::group(&p, &[], 3).is_empty());
        assert!(
            Row::group(&p, &[(intro, 1), (end, 1)], 3)[0]
                .heading
                .is_none()
        );
    }
}
