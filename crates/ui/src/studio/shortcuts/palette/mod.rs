//! One launcher for application commands and fast document navigation.
//! Only build the index while the dialog is open.
mod catalog;
use super::{Entry, Studio};
use crate::widgets::*;
use catalog::Index;
use gpui_kit::{
    AnyElement, App, Entity, FontWeight, Role, ScrollStrategy, Subscription, TestSupportExt as _,
    UniformListScrollHandle, WeakEntity, Window,
    component::{
        ActiveTheme, Selectable, Sizable, WindowExt,
        button::{Button, ButtonVariants},
        h_flex,
        input::{Enter, Input, InputEvent, InputState, MoveDown, MoveUp},
        v_flex,
    },
    div,
    prelude::*,
    rems, uniform_list,
};
use lunita_application::Workspace;
use lunita_domain::Id;

#[derive(Clone, Copy, PartialEq, Eq)]
enum PaletteKind {
    Commands,
    Documents,
}

impl PaletteKind {
    fn hint(self) -> &'static str {
        match self {
            Self::Commands => "Prueba con «exportar a Word» o «ortografía»",
            Self::Documents => "Busca por título o carpeta",
        }
    }
}

#[derive(Clone, Copy)]
enum Go {
    Action(Entry),
    Document(Id),
    Settings,
    Keys,
    Trash,
    Dictionary,
    Spelling,
    Autocorrect,
    Typewriter,
    Motion,
}

struct Choice {
    go: Go,
    icon: &'static str,
    title: String,
    label: String,
}

struct Palette {
    owner: WeakEntity<Studio>,
    book: Entity<Workspace>,
    index: Index,
    input: Entity<InputState>,
    kind: PaletteKind,
    matches: Vec<usize>,
    selected: usize,
    scroll: UniformListScrollHandle,
    _listener: Subscription,
}

impl Studio {
    pub(in crate::studio) fn palette(
        &self,
        documents: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.closing || self.files.active {
            return;
        }
        let owner = cx.weak_entity();
        let book = self.book.clone();
        let index = Index::build(self, cx);
        let kind = if documents {
            PaletteKind::Documents
        } else {
            PaletteKind::Commands
        };
        let input = cx.new(|cx| InputState::new(w, cx).placeholder(kind.hint()));
        let palette = cx.new(|cx: &mut Context<Palette>| {
            let listener = cx.subscribe(&input, |p, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    p.refresh(cx);
                }
            });
            let matches = index.search("", kind);
            Palette {
                owner,
                book,
                index,
                input: input.clone(),
                kind,
                matches,
                selected: 0,
                scroll: UniformListScrollHandle::new(),
                _listener: listener,
            }
        });
        w.open_dialog(cx, move |d, w, _| {
            let owner = palette.clone();
            d.title("Acceso rápido")
                .centered()
                .w((w.rem_size() * 39.).min(content_size(w).width * 0.94))
                .child(palette.clone())
                .on_ok(move |_, w, cx| owner.read(cx).schedule(None, w))
        });
        w.on_next_frame(move |w, cx| input.update(cx, |i, cx| i.focus(w, cx)));
    }
}

impl Palette {
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.matches = self.index.search(&self.input.read(cx).value(), self.kind);
        self.select(0, cx);
    }
    fn select(&mut self, pos: usize, cx: &mut Context<Self>) {
        self.selected = pos;
        if !self.matches.is_empty() {
            self.scroll.scroll_to_item(pos, ScrollStrategy::Nearest);
        }
        cx.notify();
    }
    fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let len = self.matches.len();
        if len > 0 {
            self.select(
                (self.selected + if forward { 1 } else { len - 1 }) % len,
                cx,
            );
        }
        cx.stop_propagation();
    }

    fn schedule(&self, pos: Option<usize>, w: &mut Window) -> bool {
        let Some(&i) = self.matches.get(pos.unwrap_or(self.selected)) else {
            return false;
        };
        let go = self.index.choice(i).go;
        let owner = self.owner.clone();
        let book = self.book.clone();
        // Restore the native editor or plan view first. Dispatching through
        // the find field would send actions to a dialog that's being removed.
        w.on_next_frame(move |w, cx| {
            _ = owner.update(cx, |s, cx| {
                if s.book != book || s.closing || s.files.active {
                    return;
                }
                s.focus_content(w, cx);
                match go {
                    Go::Action(entry) => w.dispatch_action((entry.action)(), cx),
                    Go::Document(id) => {
                        let p = book.read(cx).project();
                        if p.node(id).is_some() && !p.in_trash(id) {
                            s.open_passage(id, None, w, cx);
                        }
                    }
                    Go::Settings => s.open_settings(w, cx),
                    Go::Keys => s.shortcuts(w, cx),
                    Go::Trash => s.select(Id::TRASH, w, cx),
                    Go::Dictionary => s.show_dictionary(w, cx),
                    Go::Spelling => s.preference(cx, |p| p.spelling = !p.spelling),
                    Go::Autocorrect => s.preference(cx, |p| p.autocorrect = !p.autocorrect),
                    Go::Typewriter => s.preference(cx, |p| p.typewriter = !p.typewriter),
                    Go::Motion => s.preference(cx, |p| p.reduced_motion = !p.reduced_motion),
                }
            });
        });
        true
    }

    fn scope(&self, kind: PaletteKind, cx: &Context<Self>) -> Button {
        let (id, title) = match kind {
            PaletteKind::Commands => ("palette-commands", "Acciones"),
            PaletteKind::Documents => ("palette-docs", "Documentos"),
        };
        Button::new(id)
            .small()
            .ghost()
            .label(title)
            .selected(self.kind == kind)
            .aria_selected(self.kind == kind)
            .on_click(cx.listener(move |s, _, w, cx| {
                s.kind = kind;
                s.refresh(cx);
                s.input.update(cx, |i, cx| {
                    i.set_placeholder(kind.hint(), w, cx);
                    i.focus(w, cx);
                });
            }))
    }
    fn row(&self, pos: usize, narrow: bool, owner: WeakEntity<Self>, cx: &App) -> AnyElement {
        let item = self.index.choice(self.matches[pos]);
        let t = cx.theme();
        let active = pos == self.selected;
        let caption = if item.label.is_empty() {
            item.title.clone()
        } else {
            format!("{} · {}", item.title, item.label)
        };
        let detail = div()
            .text_size(tiny())
            .truncate()
            .text_color(t.muted_foreground)
            .child(item.label.clone());
        let title = div()
            .text_sm()
            .truncate()
            .min_w_0()
            .font_weight(FontWeight::MEDIUM)
            .child(item.title.clone());
        let mut row = h_flex()
            .id(("palette-item", pos))
            .test_support()
            .role(Role::ListBoxOption)
            .aria_selected(active)
            .aria_label(caption)
            .w_full()
            .px_3()
            .gap_2()
            .rounded_md()
            .cursor_pointer()
            .when(active, |v| {
                v.bg(t.sidebar_accent)
                    .text_color(t.sidebar_accent_foreground)
            })
            .when(!active, |v| v.hover(|v| v.bg(t.list_hover)))
            .child(icon(item.icon).flex_none().text_color(if active {
                t.primary
            } else {
                t.muted_foreground
            }));
        if narrow {
            row = row.h(rems(3.125)).child(
                v_flex()
                    .gap_0p5()
                    .flex_1()
                    .min_w_0()
                    .child(title)
                    .child(detail),
            );
        } else {
            row = row
                .h(rems(2.6))
                .child(title.flex_1())
                .child(detail.max_w(rems(13.)));
        }
        row.on_click(move |_, w, cx| {
            if owner
                .read_with(cx, |s, _| s.schedule(Some(pos), w))
                .unwrap_or(false)
            {
                w.close_dialog(cx);
            }
        })
        .into_any_element()
    }
}

impl Render for Palette {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let room = content_size(w);
        let narrow = room.width / w.rem_size() < 30.;
        let short = room.height / w.rem_size() < 22.;
        let count = self.matches.len();
        let t = cx.theme();
        let tabs = h_flex()
            .w_full()
            .gap_1()
            .flex_none()
            .child(self.scope(PaletteKind::Commands, cx))
            .child(self.scope(PaletteKind::Documents, cx))
            .when(!narrow, |v| {
                v.child(div().flex_1()).child(
                    div()
                        .text_size(tiny())
                        .text_color(t.muted_foreground)
                        .child(if count == 1 {
                            "1 resultado".to_owned()
                        } else {
                            format!("{} resultados", number(count))
                        }),
                )
            });
        let owner = cx.entity();
        let row = if narrow { 3.125 } else { 2.6 };
        let space = room.height / w.rem_size() - if short { 8. } else { 14. };
        let height = (space / row).floor().clamp(1., 8.) * row;
        let results = if count == 0 {
            let caption = if self.kind == PaletteKind::Documents {
                "No hay títulos que coincidan"
            } else {
                "No hay acciones que coincidan"
            };
            div()
                .w_full()
                .h(rems(row))
                .id("palette-empty")
                .test_support()
                .role(Role::Label)
                .aria_label(caption)
                .text_center()
                .text_sm()
                .text_color(t.muted_foreground)
                .pt_2()
                .child(caption)
                .into_any_element()
        } else {
            div()
                .w_full()
                .flex_none()
                .overflow_hidden()
                .h(rems(height.min(row * count as f32)))
                .child(
                    uniform_list("palette-results", count, move |range, _, cx| {
                        owner.read_with(cx, |p, cx| {
                            range
                                .map(|i| p.row(i, narrow, owner.downgrade(), cx))
                                .collect::<Vec<_>>()
                        })
                    })
                    .track_scroll(&self.scroll)
                    .size_full(),
                )
                .into_any_element()
        };
        let docs = self.kind == PaletteKind::Documents;
        v_flex()
            .w_full()
            .flex_none()
            .gap_2()
            .when(short, |v| v.gap_1())
            .capture_action(cx.listener(|s, _: &MoveUp, _, cx| s.step(false, cx)))
            .capture_action(cx.listener(|s, _: &MoveDown, _, cx| s.step(true, cx)))
            .capture_action(cx.listener(|s, _: &Enter, w, cx| {
                cx.stop_propagation();
                if s.schedule(None, w) {
                    w.close_dialog(cx);
                }
            }))
            .child(tabs)
            .child(Input::new(&self.input).aria_label(if docs {
                "Título o carpeta"
            } else {
                "Buscar una acción"
            }))
            .child(results)
            .when(!short, |v| {
                v.child(
                    h_flex()
                        .gap_2()
                        .w_full()
                        .pt_2()
                        .border_t_1()
                        .border_color(t.border)
                        .text_size(tiny())
                        .text_color(t.muted_foreground)
                        .child("↑ ↓  Recorrer")
                        .child("·")
                        .child("Intro  Abrir")
                        .child(div().flex_1())
                        .child("Esc  Cerrar"),
                )
            })
    }
}
