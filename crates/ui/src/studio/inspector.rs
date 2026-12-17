//! Local notes apply to one stable node, even if focus changes before an event arrives.
use super::{
    Studio,
    binder::{meter, status_dot},
    forms::Field,
};
use crate::{editor::Comparison, theme, widgets::*};
use gpui_kit::{
    AnyElement, App, Entity, FontWeight, Role, Subscription, Task, TestSupportExt as _, Window,
    component::{
        ActiveTheme, Disableable, Selectable, WindowExt,
        button::{Button, ButtonVariants},
        checkbox::Checkbox,
        dialog::{DialogAction, DialogClose, DialogFooter},
        h_flex,
        input::{InputEvent, Textarea, TextareaState},
        menu::{DropdownMenu, PopupMenuItem},
        v_flex,
    },
    div,
    prelude::*,
    rems, uniform_list,
};
use lunita_application::{Snapshot, Workspace};
use lunita_domain::{Details, Document, Id, Status};

pub(super) struct Inspector {
    id: Id,
    summary: Entity<TextareaState>,
    notes: Entity<TextareaState>,
    _listeners: [Subscription; 2],
    pub(super) history: bool,
    versions: Option<Vec<Snapshot>>,
    job: Option<Task<()>>,
}
impl Inspector {
    // Entering the bin hides the inspector even if the same scene is
    // restored later. Cancel any pending comparison for the previous page.
    pub(super) fn suspend(&mut self) {
        self.job = None;
        self.versions = None;
    }

    pub(super) fn new(
        book: &Entity<Workspace>,
        history: bool,
        w: &mut Window,
        cx: &mut Context<Studio>,
    ) -> Self {
        let b = book.read(cx);
        let id = b.selected();
        let details = b.project().node(id).unwrap().details.clone();
        let mut field = |initial: String, placeholder: &'static str, notes: bool| {
            let input = cx.new(|cx| {
                TextareaState::new(w, cx)
                    .rows(4)
                    .placeholder(placeholder)
                    .default_value(initial)
            });
            let listener = cx.subscribe_in(&input, w, move |s, field, event, w, cx| {
                if matches!(event, InputEvent::Change) {
                    let value = field.read(cx).value().to_string();
                    s.update_details(id, w, cx, move |d| {
                        if notes {
                            d.notes = value;
                        } else {
                            d.synopsis = value;
                        }
                    });
                }
            });
            (input, listener)
        };
        let (summary, a) = field(details.synopsis, "¿Qué pasa en esta escena?", false);
        let (notes, b) = field(details.notes, "Escribe una nota privada…", true);
        Self {
            id,
            summary,
            notes,
            _listeners: [a, b],
            history,
            versions: None,
            job: None,
        }
    }
}

fn section(symbol: &str, title: &'static str, cx: &App) -> impl IntoElement {
    h_flex()
        .gap_2()
        .text_size(rems(0.84))
        .font_weight(FontWeight::SEMIBOLD)
        .child(icon(symbol).text_color(cx.theme().muted_foreground))
        .child(title)
}
fn separator(cx: &App) -> impl IntoElement {
    div().h_px().flex_none().bg(cx.theme().border).w_full()
}

impl Studio {
    pub(super) fn update_details(
        &mut self,
        id: Id,
        w: &mut Window,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut Details),
    ) {
        match self.book.update(cx, |b, _| b.metadata(id, f)) {
            Ok(()) => self.changed(w, cx),
            Err(e) => {
                self.notice = Some(e.to_string());
                cx.notify();
            }
        }
    }

    pub(super) fn sync_inspector(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.inspector.id != self.book.read(cx).selected() {
            self.inspector = Inspector::new(&self.book, self.inspector.history, w, cx);
        }
        if self.inspector.history && self.inspector.job.is_none() {
            self.read_versions(w, cx);
        }
    }
    pub(super) fn history(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.plan.mode == super::Mode::Atlas {
            self.mode(super::Mode::Write, w, cx);
        }
        self.inspector.history = !self.inspector.history;
        if self.inspector.history {
            self.read_versions(w, cx);
        }
        cx.notify();
    }
    pub(super) fn read_versions(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.load_selected(w, cx);
        let id = self.inspector.id;
        let io = self.io.clone();
        self.inspector.job = Some(cx.spawn_in(w, async move |this, cx| {
            let result = io.run(move |repo| repo.versions(id)).await;
            _ = this.update(cx, |s, cx| {
                if s.inspector.id == id {
                    match result {
                        Ok(versions) => s.inspector.versions = Some(versions),
                        Err(e) => s.notice = Some(e.to_string()),
                    }
                    cx.notify();
                }
            });
        }));
    }
    fn compare(&mut self, version: u64, name: String, w: &mut Window, cx: &mut Context<Self>) {
        let id = self.inspector.id;
        let io = self.io.clone();
        self.inspector.job = Some(cx.spawn_in(w, async move |this, cx| {
            let result = io.run(move |repo| repo.version(id, version)).await;
            _ = this.update_in(cx, |s, w, cx| {
                if s.inspector.id != id {
                    return;
                }
                match result {
                    Ok(body) => s.show_version(id, name, body, w, cx),
                    Err(e) => {
                        s.notice = Some(e.to_string());
                        cx.notify();
                    }
                }
            });
        }));
    }
    fn show_version(
        &self,
        id: Id,
        name: String,
        old: Document,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let b = self.book.read(cx);
        let Some(draft) = b.draft(id) else { return };
        let current = draft.body().clone();
        let title = b.project().node(id).unwrap().title.clone();
        let delta = current.words().abs_diff(old.words());
        let increase = current.words() > old.words();
        let preview = cx.new(|cx| Comparison::new(current, old.clone(), &self.prefs, cx));
        let weak = cx.weak_entity();
        w.open_dialog(cx, move |d, w, cx| {
            let weak = weak.clone();
            let old = old.clone();
            let area = content_size(w);
            let space = area.width / w.rem_size();
            let narrow = space < 36.;
            let stacked = space < 31.;
            let height = (area.height - w.rem_size() * if stacked { 8.6 } else { 7.45 })
                .min(area.height * 0.68)
                .max(w.rem_size() * 4.);
            let warning = div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .when(space < 48., |v| v.text_size(tiny()))
                .child(if space < 54. {
                    "Se conservará la versión actual."
                } else {
                    "Al restaurar, se guardará la versión actual como «Antes de restaurar»."
                });
            let actions =
                DialogFooter::new()
                    .flex_none()
                    .items_center()
                    .h(rems(2.))
                    // The kit's action and close wrappers fill their parent.
                    .child(div().flex_none().w(rems(6.)).h_full().child(
                        DialogClose::new().trigger(|b| b.outline().label("Cancelar").w_full()),
                    ))
                    .child(
                        div()
                            .flex_none()
                            .w(rems(if narrow { 6.6 } else { 12.6 }))
                            .h_full()
                            .child(
                                DialogAction::new().child(
                                    Button::new("restore")
                                        .primary()
                                        .w_full()
                                        .label(if narrow {
                                            "Restaurar"
                                        } else {
                                            "Restaurar instantánea"
                                        })
                                        .accessibility_label("Restaurar instantánea")
                                        .tooltip(format!("Restaurar «{name}»")),
                                ),
                            ),
                    );
            d.title(
                h_flex()
                    .w_full()
                    .pr_7()
                    .min_w_0()
                    .gap_3()
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .child(format!("Comparar · {name}")),
                    )
                    .when(!narrow, |row| {
                        row.child(rule(cx)).child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(title.clone()),
                        )
                    })
                    .child(div().flex_1())
                    .when(delta > 0, |row| {
                        let sign = if increase { "+" } else { "−" };
                        let label = format!("Actual · {sign}{}", word_label(delta));
                        let visible = if stacked {
                            format!("Actual {sign}{}", number(delta))
                        } else {
                            label.clone()
                        };
                        let (paper, ink) = theme::revision(increase, cx);
                        row.child(
                            div()
                                .id("word-delta")
                                .role(Role::Label)
                                .aria_label(label.clone())
                                .test_support()
                                .flex_none()
                                .px_2()
                                .py_0p5()
                                .rounded_md()
                                .bg(paper)
                                .text_color(ink)
                                .text_size(tiny())
                                .child(visible),
                        )
                    }),
            )
            .centered()
            .w((w.rem_size() * 75.).min(area.width * 0.94))
            .child(div().w_full().h(height).flex_none().child(preview.clone()))
            .footer(if stacked {
                v_flex()
                    .w_full()
                    .gap_1()
                    .child(warning)
                    .child(h_flex().justify_end().child(actions))
                    .into_any_element()
            } else {
                h_flex()
                    .w_full()
                    .gap_3()
                    .child(div().flex_1().min_w_0().child(warning))
                    .child(actions)
                    .into_any_element()
            })
            .on_ok(move |_, w, cx| {
                _ = weak.update(cx, |s, cx| {
                    match s.book.update(cx, |b, _| b.restore_version(id, old.clone())) {
                        Ok(()) => {
                            s.editor.update(cx, |e, cx| e.reset(cx));
                            if let Some(p) = &s.split
                                && p.other.read(cx).id == id
                            {
                                p.other.update(cx, |e, cx| e.reset(cx));
                            }
                            s.save(w, cx);
                        }
                        Err(e) => s.notice = Some(e.to_string()),
                    }
                    cx.notify();
                });
                true
            })
        });
    }
    fn versions(&self, cx: &Context<Self>) -> AnyElement {
        let id = self.inspector.id;
        let owner = cx.entity();
        let count = self.inspector.versions.as_ref().map(Vec::len);
        let available = self.book.read(cx).current().is_some();
        let now = jiff::Zoned::now();
        let items = uniform_list(
            "versions",
            count.unwrap_or_default(),
            move |range, _, cx| {
                let versions = owner
                    .read(cx)
                    .inspector
                    .versions
                    .as_deref()
                    .unwrap_or_default();
                let t = cx.theme();
                range
                    .filter_map(|ix| {
                        let record = versions.get(ix)?;
                        let version = record.id;
                        let weak = owner.downgrade();
                        let name = record.name.clone();
                        let date = crate::dates::snapshot(record.created, &now);
                        let size = word_label(record.words);
                        let row = Button::new(("version", version))
                            .ghost()
                            .w_full()
                            .h(rems(4.95))
                            .px_2()
                            .accessibility_label(format!("Comparar {name} · {date} · {size}"))
                            .tooltip(format!("Comparar con «{name}»"))
                            .disabled(!available)
                            .child(
                                v_flex()
                                    .w_full()
                                    .min_w_0()
                                    .gap_0p5()
                                    .text_sm()
                                    .font_weight(FontWeight::NORMAL)
                                    .child(
                                        div()
                                            .truncate()
                                            .text_color(t.foreground)
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(name.clone()),
                                    )
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(tiny())
                                            .text_color(t.muted_foreground)
                                            .child(date),
                                    )
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(tiny())
                                            .text_color(t.primary)
                                            .child(format!("{size} · Comparar")),
                                    ),
                            )
                            .on_click(move |_, w, cx| {
                                _ = weak
                                    .update(cx, |s, cx| s.compare(version, name.clone(), w, cx));
                            });
                        Some(
                            div()
                                .w_full()
                                .h(rems(5.35))
                                .pt(rems(0.19))
                                .when(ix + 1 < versions.len(), |v| {
                                    v.border_b_1().border_color(t.border)
                                })
                                .child(row),
                        )
                    })
                    .collect::<Vec<_>>()
            },
        );
        v_flex().flex_1().min_h_0().p_4().gap_3()
            .child(Button::new("snapshot").outline().label("Nueva instantánea").icon(icon("clock-plus"))
                .disabled(!available)
                .on_click(cx.listener(move|s,_,w,cx|s.prompt(Field::Snapshot(id),w,cx))))
            .when(count.unwrap_or_default()==0, |v| {
                let message = if count.is_some() {
                    "Guarda una versión del texto antes de empezar a revisarlo. Aquí podrás compararla y recuperarla."
                } else {
                    "Buscando instantáneas…"
                };
                v.child(div().text_sm().text_color(cx.theme().muted_foreground).child(message))
            })
            .child(items.flex_1().min_h_0().w_full()).into_any_element()
    }

    pub(super) fn status_menu(&self, id: Id, cx: &Context<Self>) -> AnyElement {
        let status = self
            .book
            .read(cx)
            .project()
            .node(id)
            .unwrap()
            .details
            .status;
        let weak = cx.weak_entity();
        let hue = theme::status(status, cx);
        let fg = if cx.theme().is_dark() {
            hue
        } else {
            cx.theme().foreground
        };
        Button::new(("status", id.get()))
            .ghost()
            .accessibility_label(format!("Estado · {}", status.label()))
            .child(
                h_flex()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .gap_1p5()
                    .bg(hue.opacity(0.13))
                    .text_size(tiny())
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(fg)
                    .child(status_dot(status, cx))
                    .child(status.label())
                    .child(icon("chevron-down").size_3()),
            )
            .dropdown_menu(move |mut menu, _, _| {
                for option in Status::ALL {
                    let weak = weak.clone();
                    menu = menu.item(
                        PopupMenuItem::new(option.label())
                            .checked(status == option)
                            .on_click(move |_, w, cx| {
                                _ = weak.update(cx, |s, cx| {
                                    s.update_details(id, w, cx, |d| d.status = option)
                                });
                            }),
                    );
                }
                menu
            })
            .into_any_element()
    }

    fn metadata_panel(&self, cx: &Context<Self>) -> AnyElement {
        let b = self.book.read(cx);
        let id = b.selected();
        let node = b.project().node(id).unwrap();
        let d = &node.details;
        let t = cx.theme();
        let totals = b.section(id);
        let own = if id == Id::MANUSCRIPT {
            b.project().goal()
        } else {
            d.goal
        };
        let (words, goal) =
            totals.map_or((node.words, own as usize), |s| (s.covered_words, s.goal));
        let inherited = totals.filter(|s| s.goal > 0 && own == 0);
        let progress = if goal > 0 {
            word_progress(words, goal)
        } else {
            "Definir una meta".into()
        };
        let goal_field = if id == Id::MANUSCRIPT {
            Field::BookGoal
        } else {
            Field::Goal(id)
        };
        let label = if d.label.is_empty() {
            "Añadir".into()
        } else {
            d.label.clone()
        };
        let row = |name| {
            h_flex()
                .w_full()
                .justify_between()
                .gap_1()
                .text_size(rems(0.81))
                .child(div().text_color(t.muted_foreground).child(name))
        };
        let text = |symbol, title, field: &Entity<TextareaState>, height| {
            v_flex()
                .flex_none()
                .gap_2()
                .child(section(symbol, title, cx))
                .child(
                    Textarea::new(field)
                        .aria_label(title)
                        .h(rems(height))
                        .text_sm()
                        .bg(t.background)
                        .border_color(t.input)
                        .text_color(t.sidebar_foreground),
                )
        };
        v_flex()
            .flex_1()
            .min_h_0()
            .id("metadata")
            .overflow_y_scroll()
            .px_4()
            .py_4()
            .gap_4()
            .child(text(
                "text-align-start",
                "Sinopsis",
                &self.inspector.summary,
                7.85,
            ))
            .child(separator(cx))
            .child(
                v_flex()
                    .gap_1()
                    .flex_none()
                    .child(row("Estado").child(self.status_menu(id, cx)))
                    .child(
                        row("Etiqueta").child(
                            Button::new("tag")
                                .ghost()
                                .accessibility_label("Cambiar etiqueta")
                                .child(
                                    h_flex()
                                        .max_w(rems(self.prefs.right_width - 8.))
                                        .gap_1p5()
                                        .text_size(tiny())
                                        .px_2()
                                        .py_1()
                                        .rounded_md()
                                        .text_color(theme::tag(cx))
                                        .bg(theme::tag(cx).opacity(0.09))
                                        .child(icon("tag").size_3p5())
                                        .child(div().min_w_0().truncate().child(label))
                                        .child(icon("chevron-down").size_3()),
                                )
                                .on_click(
                                    cx.listener(move |s, _, w, cx| s.prompt(Field::Tag(id), w, cx)),
                                ),
                        ),
                    )
                    .when(b.project().root(id) == Some(Id::MANUSCRIPT), |panel| {
                        panel.child(
                            div().mt_2().child(
                                Checkbox::new("include")
                                    .label("Incluir al compilar")
                                    .checked(d.compile)
                                    .on_change(cx.listener(move |s, value: &bool, w, cx| {
                                        s.update_details(id, w, cx, |d| d.compile = *value)
                                    })),
                            ),
                        )
                    }),
            )
            .child(separator(cx))
            .child(text("sticky-note", "Notas", &self.inspector.notes, 7.45))
            .child(separator(cx))
            .child(
                v_flex()
                    .id("goal")
                    .role(Role::Button)
                    .cursor_pointer()
                    .gap_3()
                    .flex_none()
                    .aria_label("Cambiar meta de palabras")
                    .hover(|el| el.text_color(t.primary))
                    .child(
                        h_flex()
                            .justify_between()
                            .child(section(
                                "target",
                                if inherited.is_some_and(|s| s.is_partial()) {
                                    "Meta parcial"
                                } else if id == Id::MANUSCRIPT {
                                    "Meta del manuscrito"
                                } else if node.is_folder() {
                                    "Meta de la carpeta"
                                } else {
                                    "Meta de la escena"
                                },
                                cx,
                            ))
                            .child(icon("pencil").size_3p5().text_color(t.muted_foreground)),
                    )
                    .when(goal > 0, |e| e.child(meter(words as f32 / goal as f32, cx)))
                    .child(
                        div()
                            .text_size(tiny())
                            .text_color(t.muted_foreground)
                            .id("goal-progress")
                            .role(Role::Label)
                            .aria_label(progress.clone())
                            .test_support()
                            .child(progress),
                    )
                    .when_some(inherited, |e, totals| {
                        let detail = goal_coverage(totals);
                        e.child(
                            div()
                                .id("goal-coverage")
                                .role(Role::Label)
                                .aria_label(detail.clone())
                                .test_support()
                                .text_size(tiny())
                                .text_color(t.muted_foreground)
                                .child(detail),
                        )
                    })
                    .on_click(cx.listener(move |s, _, w, cx| s.prompt(goal_field, w, cx))),
            )
            .child(separator(cx))
            .child({
                let count = b.project().comments(id).map_or(0, |notes| notes.pending());
                let caption = if count == 0 {
                    "Comentarios".to_string()
                } else {
                    format!("Comentarios  ·  {}", number(count))
                };
                Button::new("scene-comments")
                    .outline()
                    .w_full()
                    .accessibility_label(caption.clone())
                    .tooltip(self.tip(super::ShowComments))
                    .icon(icon("message-square-text"))
                    .label(caption)
                    .on_click(cx.listener(|s, _, w, cx| s.comments(false, w, cx)))
            })
            .into_any_element()
    }
    pub(super) fn panel(&self, w: &Window, cx: &Context<Self>) -> AnyElement {
        if let Some(review) = &self.review {
            return self.review_panel(review, w, cx);
        }
        let t = cx.theme();
        let history = self.inspector.history;
        let count = self.book.read(cx).snapshot_count(self.inspector.id);
        let tip = if history {
            "Volver al inspector".to_owned()
        } else {
            self.tip(super::ShowVersions)
        };
        let name = if count == 1 {
            "1 instantánea".to_owned()
        } else {
            format!("{} instantáneas", number(count))
        };
        let badge = || {
            div()
                .id("snapshot-count")
                .test_support()
                .role(Role::Label)
                .aria_label(name.clone())
                .rounded_full()
                .min_w(rems(1.22))
                .px_1()
                .text_center()
                .bg(t.sidebar_accent)
                .text_color(t.sidebar_accent_foreground)
                .text_size(tiny())
                .font_weight(FontWeight::SEMIBOLD)
                .child(if count > 99 {
                    "99+".to_owned()
                } else {
                    number(count)
                })
        };
        v_flex()
            .h_full()
            .flex_none()
            .w_full()
            .bg(t.sidebar.opacity(0.63))
            .border_l_1()
            .border_color(t.border)
            .child(
                h_flex()
                    .h_12()
                    .pl_4()
                    .pr_3()
                    .gap_2()
                    .flex_none()
                    .border_b_1()
                    .border_color(t.border)
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(if history {
                                "Instantáneas"
                            } else {
                                "Inspector"
                            }),
                    )
                    .when(history && count > 0, |header| header.child(badge()))
                    .child(div().flex_1())
                    .when(!history, |v| v.child(self.atlas_inspector(cx)))
                    .child(
                        Button::new("history")
                            .ghost()
                            .selected(history)
                            .accessibility_label(format!("{tip} · {name}"))
                            .tooltip(tip)
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .child(icon(if history {
                                        "chevron-left"
                                    } else {
                                        "rotate-ccw-clock"
                                    }))
                                    .when(!history && count > 0, |row| row.child(badge())),
                            )
                            .on_click(cx.listener(|s, _, w, cx| s.history(w, cx))),
                    ),
            )
            .child(if history {
                self.versions(cx)
            } else {
                self.metadata_panel(cx)
            })
            .into_any_element()
    }
}
