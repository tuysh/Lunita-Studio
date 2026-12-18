//! Atlas is a projection over research documents, local to the active project.
//! Its search fields and virtual lists only exist while this view is visible.
mod directory;
mod forms;
mod matrix;
mod profile;

use super::{Inspector, Mode, Studio};
use crate::{theme, widgets::*};
use gpui_kit::{
    AnyElement, App, Entity, FocusHandle, FontWeight, Hsla, KeyDownEvent, Role, ScrollStrategy,
    Subscription, TestSupportExt as _, UniformListScrollHandle, WeakEntity, Window,
    component::{
        ActiveTheme, Disableable, Selectable, Sizable, WindowExt,
        button::{Button, ButtonVariants},
        h_flex,
        input::{Input, InputEvent, InputState},
        v_flex,
    },
    div,
    prelude::*,
    rems, rgb, uniform_list,
};
use lunita_application::{Failure, Result, Workspace};
use lunita_domain::{Category, Id, Project};

fn kind(c: Category) -> &'static str {
    match c {
        Category::Character => "Personaje",
        Category::Place => "Lugar",
        Category::Plot => "Trama",
    }
}
fn symbol(c: Category) -> &'static str {
    match c {
        Category::Character => "users-round",
        Category::Place => "map-pin",
        Category::Plot => "waypoints",
    }
}
fn ink(c: Category, cx: &App) -> Hsla {
    let (day, night) = match c {
        Category::Character => (0x6548af, 0xc8b2ff),
        Category::Place => (0x226e69, 0x78d5c1),
        Category::Plot => (0x985034, 0xffbb92),
    };
    rgb(if cx.theme().is_dark() { night } else { day }).into()
}
fn fields(c: Category) -> [&'static str; 3] {
    match c {
        Category::Character => ["Papel", "Retrato", "Deseo y conflicto"],
        Category::Place => ["Región", "Descripción", "Atmósfera y detalles"],
        Category::Plot => [
            "Tipo de trama",
            "Punto de partida",
            "Desarrollo y desenlace",
        ],
    }
}
fn occurrences(n: usize) -> String {
    if n == 1 {
        "1 escena".into()
    } else {
        format!("{} escenas", number(n))
    }
}

#[derive(Clone, Copy)]
enum Entry {
    Section(Category, usize),
    Profile(Id),
}

pub(super) struct Atlas {
    studio: WeakEntity<Studio>,
    book: Entity<Workspace>,
    focus: FocusHandle,
    query: Entity<InputState>,
    _search: Subscription,
    current: Option<Id>,
    scene: Option<Id>,
    related: bool,
    detail: bool,
    rows: Vec<Entry>,
    scenes: Vec<Id>,
    index: UniformListScrollHandle,
    links: UniformListScrollHandle,
    grid: UniformListScrollHandle,
    matrix: bool,
    group: Category,
    start: usize,
    error: Option<String>,
}

impl Studio {
    pub(super) fn show_atlas(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let owner = cx.weak_entity();
        let book = self.book.clone();
        let focus = self.plan.focus.clone();
        self.atlas = Some(cx.new(|cx| Atlas::new(owner, book, focus, w, cx)));
    }
    pub(super) fn atlas_inspector(&self, cx: &Context<Self>) -> AnyElement {
        let b = self.book.read(cx);
        let p = b.project();
        let id = b.selected();
        let reference = p.is_reference(id);
        if !reference && !p.is_scene(id) {
            return div().into_any_element();
        }
        let profiles: Vec<_> = p.profiles_for(id).collect();
        let attach = reference && p.profile(id).is_none();
        let tip = if attach {
            "Añadir al Atlas…".to_string()
        } else if profiles.is_empty() {
            self.tip(super::OpenAtlas)
        } else {
            let titles = profiles
                .iter()
                .take(4)
                .filter_map(|&id| p.node(id))
                .map(|n| n.title.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            format!("Atlas · {titles}")
        };
        let width = self.prefs.right_width;
        Button::new("atlas-inspector")
            .ghost()
            .small()
            .icon(icon(if attach { "link-2" } else { "compass" }))
            .when(!profiles.is_empty() && width >= 16., |b| {
                b.label(number(profiles.len()))
            })
            .accessibility_label(tip.clone())
            .tooltip(tip)
            .on_click(cx.listener(move |s, _, w, cx| {
                s.mode(Mode::Atlas, w, cx);
                if let Some(atlas) = &s.atlas {
                    atlas.update(cx, |a, cx| {
                        if attach {
                            a.edit(Some(id), w, cx);
                        } else if !profiles.is_empty() {
                            a.related = true;
                            a.rebuild(cx);
                        }
                    });
                }
            }))
            .into_any_element()
    }
}

impl Atlas {
    fn new(
        studio: WeakEntity<Studio>,
        book: Entity<Workspace>,
        focus: FocusHandle,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let query = cx.new(|cx| InputState::new(w, cx).placeholder("Buscar en el Atlas…"));
        let search = cx.subscribe(&query, |s: &mut Self, _, ev, cx| {
            if matches!(ev, InputEvent::Change) {
                s.rebuild(cx);
            }
        });
        let b = book.read(cx);
        let p = b.project();
        let id = b.selected();
        let scene = p.is_scene(id).then_some(id);
        let current = if p.is_reference(id) && p.profile(id).is_some() {
            Some(id)
        } else {
            p.profiles_for(id).next()
        };
        let group = current
            .and_then(|id| p.profile(id))
            .map(|p| p.category())
            .unwrap_or_default();
        let scenes = p
            .subtree(Id::MANUSCRIPT)
            .into_iter()
            .filter(|&id| p.node(id).is_some_and(|n| !n.is_folder()))
            .collect();
        let mut this = Self {
            studio,
            book,
            focus,
            current,
            query,
            _search: search,
            scene,
            related: false,
            detail: false,
            rows: vec![],
            scenes,
            index: UniformListScrollHandle::new(),
            links: UniformListScrollHandle::new(),
            grid: UniformListScrollHandle::new(),
            matrix: false,
            group,
            start: 0,
            error: None,
        };
        this.rebuild(cx);
        this
    }

    fn choose(&mut self, id: Id, w: &mut Window, cx: &mut Context<Self>) {
        self.current = Some(id);
        self.detail = true;
        self.matrix = false;
        self.links = UniformListScrollHandle::new();
        if let Some(profile) = self.book.read(cx).project().profile(id) {
            self.group = profile.category();
            self.start = 0;
        }
        self.focus.focus(w, cx);
        self.reveal();
        cx.notify();
    }
    fn open(&self, id: Id, w: &mut Window, cx: &mut Context<Self>) {
        _ = self.studio.update(cx, |s, cx| {
            let p = s.book.read(cx).project();
            if p.is_reference(id) || p.is_scene(id) {
                s.select(id, w, cx);
            }
        });
    }

    fn change<T>(
        &self,
        metadata: Option<Id>,
        w: &mut Window,
        cx: &mut App,
        edit: impl FnOnce(&mut Workspace) -> Result<T>,
    ) -> Result<T> {
        self.studio
            .update(cx, |s, cx| {
                if s.book != self.book || s.closing || s.files.active {
                    return Err(Failure::Message(
                        "Espera a que termine la operación actual.".into(),
                    ));
                }
                let v = s.book.update(cx, |b, _| edit(b))?;
                if metadata == Some(s.book.read(cx).selected()) {
                    s.inspector = Inspector::new(&s.book, s.inspector.history, w, cx);
                    s.sync_inspector(w, cx);
                }
                s.changed(w, cx);
                Ok(v)
            })
            .map_err(|_| Failure::Disconnected)?
    }
    fn link(&mut self, id: Id, scene: Id, linked: bool, w: &mut Window, cx: &mut Context<Self>) {
        let result = self.change(None, w, cx, |b| b.link_scene(id, scene, linked));
        self.error = result.err().map(|e| e.to_string());
        if self.related {
            self.rebuild(cx);
        }
        cx.notify();
    }

    fn keys(&mut self, ev: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let key = &ev.keystroke;
        if key.modifiers.modified() || !self.focus.is_focused(w) {
            return;
        }
        if self.matrix {
            return;
        }
        let rows = self
            .rows
            .iter()
            .filter_map(|e| match e {
                Entry::Profile(id) => Some(*id),
                _ => None,
            })
            .collect::<Vec<_>>();
        let Some(at) = rows.iter().position(|&id| Some(id) == self.current) else {
            return;
        };
        let next = match key.key.as_str() {
            "up" => at.saturating_sub(1),
            "down" => (at + 1).min(rows.len() - 1),
            "home" => 0,
            "end" => rows.len() - 1,
            "enter" => {
                self.open(rows[at], w, cx);
                return;
            }
            "f2" => {
                self.edit(Some(rows[at]), w, cx);
                return;
            }
            _ => return,
        };
        self.choose(rows[next], w, cx);
    }
    fn bar(&self, width: f32, short: bool, cx: &Context<Self>) -> AnyElement {
        let t = cx.theme();
        let small = width < 35.;
        let toggle =
            |active: bool, name: &'static str, icon_name: &'static str, caption: &'static str| {
                Button::new(name)
                    .small()
                    .ghost()
                    .selected(active)
                    .icon(icon(icon_name))
                    .when(!small, |b| b.label(caption))
                    .accessibility_label(caption)
                    .tooltip(caption)
            };
        let profiles = toggle(!self.matrix, "atlas-directory", "contact-round", "Perfiles")
            .on_click(cx.listener(|s, _, w, cx| {
                s.matrix = false;
                s.detail = false;
                s.focus.focus(w, cx);
                cx.notify();
            }));
        let map = toggle(self.matrix, "atlas-map", "table-2", "Mapa de escenas").on_click(
            cx.listener(|s, _, w, cx| {
                s.matrix = true;
                s.focus.focus(w, cx);
                cx.notify();
            }),
        );
        h_flex()
            .h(rems(if short { 2.24 } else { 3.25 }))
            .px_3()
            .gap_2()
            .w_full()
            .flex_none()
            .border_b_1()
            .border_color(t.border)
            .when(width > 49., |v| {
                v.child(icon("compass").size_5().text_color(t.primary))
                    .child(
                        div()
                            .font_family(theme::PROSE)
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Atlas de la historia"),
                    )
                    .child(div().mx_2().child(rule(cx)))
            })
            .child(profiles)
            .child(map)
            .child(div().flex_1())
            .child(
                Button::new("atlas-existing")
                    .when(short, |v| v.small())
                    .ghost()
                    .icon(icon("link-2"))
                    .when(width > 42., |b| b.label("Desde Investigación"))
                    .tooltip("Añadir un documento de Investigación")
                    .accessibility_label("Añadir desde Investigación")
                    .on_click(cx.listener(|s, _, w, cx| s.attach(w, cx))),
            )
            .child(
                Button::new("atlas-new")
                    .when(short, |v| v.small())
                    .primary()
                    .icon(icon("plus"))
                    .when(width > 23., |b| b.label("Nuevo perfil"))
                    .accessibility_label("Nuevo perfil")
                    .tooltip("Nuevo perfil")
                    .on_click(cx.listener(|s, _, w, cx| s.edit(None, w, cx))),
            )
            .into_any_element()
    }
}

impl Render for Atlas {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = self.studio.upgrade().map_or_else(
            || content_size(w).width / w.rem_size(),
            |s| s.read(cx).panels(w, cx).center,
        );
        let narrow = width < 43.;
        let short = content_size(w).height / w.rem_size() < 21.;
        let show_index = !narrow || !self.detail || self.current.is_none();
        let body = if self.matrix {
            self.matrix_view(width, short, cx)
        } else {
            h_flex()
                .size_full()
                .items_stretch()
                .when(show_index, |v| v.child(self.directory(narrow, short, cx)))
                .when(!narrow || !show_index, |v| {
                    v.child(self.page(width, narrow, cx))
                })
                .into_any_element()
        };
        v_flex()
            .size_full()
            .id("atlas")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::keys))
            .child(self.bar(width, short, cx))
            .when_some(self.error.clone(), |v, e| {
                v.child(div().p_2().text_sm().text_color(cx.theme().danger).child(e))
            })
            .child(div().w_full().flex_1().min_h_0().child(body))
    }
}
