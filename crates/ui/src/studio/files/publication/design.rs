//! Edit a draft until the author explicitly saves it to the open story.
use super::*;
use gpui_kit::{
    Image, ImageFormat, ObjectFit,
    component::{
        dialog::DialogId,
        input::{Textarea, TextareaState},
        scroll::ScrollableElement as _,
    },
    img,
};
use lunita_application::{BookDesign, Pages, Paper, RunningText};

struct Designer {
    owner: Entity<Studio>,
    dialog: Option<DialogId>,
    pdf: bool,
    author: String,
    draft: BookDesign,
    picture: Option<Arc<Image>>,
    fonts: Vec<(String, String)>,
    css: Entity<TextareaState>,
    intro: Entity<TextareaState>,
    advanced: bool,
    busy: bool,
    error: Option<String>,
}

fn picture(bytes: &[u8]) -> Arc<Image> {
    Arc::new(Image::from_bytes(ImageFormat::Jpeg, bytes.to_vec()))
}

pub(super) fn show(
    owner: Entity<Studio>,
    format: Output,
    author: String,
    w: &mut Window,
    cx: &mut App,
) {
    let draft = owner.read(cx).design.clone();
    let pdf = format == Output::Pdf;
    let mut fonts = vec![
        ("Serif".into(), "Serif".into()),
        ("Sans".into(), "Sans serif".into()),
        ("Monospace".into(), "Monoespaciada".into()),
    ];
    if pdf {
        for name in owner.read(cx).library.print_fonts() {
            if !matches!(name.as_str(), "Serif" | "Monospace" | "Sans" | "Sans-Serif") {
                fonts.push((name.clone(), name));
            }
        }
        if !fonts.iter().any(|(name, _)| name == &draft.pages.family) {
            fonts.push((
                draft.pages.family.clone(),
                format!("{} (ausente)", draft.pages.family),
            ));
        }
    }
    let form = cx.new(|cx| Designer {
        fonts,
        owner,
        dialog: None,
        pdf,
        author,
        css: cx.new(|cx| {
            TextareaState::new(w, cx)
                .rows(3)
                .placeholder("h2 { color: #894838; }")
                .default_value(draft.pages.css.clone())
        }),
        intro: cx.new(|cx| {
            TextareaState::new(w, cx)
                .rows(2)
                .placeholder("<p><em>Para ti.</em></p>")
                .default_value(draft.pages.introduction.clone())
        }),
        picture: draft.cover.as_deref().map(picture),
        draft,
        advanced: false,
        busy: false,
        error: None,
    });
    let view = form.clone();
    let id = w.open_dialog(cx, move |d, w, cx| {
        let form = view.clone();
        let busy = form.read(cx).busy;
        let narrow = w.viewport_size().width / w.rem_size() < 30.;
        let sample = form.clone();
        d.title(if pdf {
            "Portada y páginas"
        } else {
            "Portada del libro"
        })
        .centered()
        .overlay_closable(false)
        .keyboard(!busy)
        .close_button(!busy)
        .w((w.rem_size() * 36.).min(w.viewport_size().width * 0.94))
        .child(form.clone())
        .when_some(form.read(cx).error.clone(), |d, e| {
            d.child(div().text_sm().text_color(cx.theme().danger).child(e))
        })
        .footer(
            DialogFooter::new()
                .w_full()
                .flex_none()
                .items_center()
                .when(pdf, |row| {
                    row.child(
                        Button::new("sample-page")
                            .outline()
                            .disabled(busy)
                            .label(if narrow { "Muestra" } else { "Ver muestra" })
                            .on_click(move |_, w, cx| sample.update(cx, |s, cx| s.sample(w, cx))),
                    )
                })
                .child(div().flex_1())
                .when(!narrow, |row| {
                    row.child(
                        DialogClose::new()
                            .trigger(|b| b.outline().disabled(busy).label("Cancelar")),
                    )
                })
                .child(
                    DialogAction::new().child(
                        Button::new("save-design")
                            .primary()
                            .disabled(busy)
                            .label(if narrow { "Guardar" } else { "Guardar diseño" }),
                    ),
                ),
        )
        .on_ok(move |_, w, cx| {
            form.update(cx, |s, cx| s.save(w, cx));
            false
        })
    });
    form.update(cx, |s, _| s.dialog = Some(id));
}

impl Designer {
    fn collect(&self, cx: &App) -> BookDesign {
        let mut design = self.draft.clone();
        design.pages.css = self.css.read(cx).value().to_string();
        design.pages.introduction = self.intro.read(cx).value().to_string();
        design
    }

    fn start(&mut self, w: &mut Window) {
        self.error = None;
        self.busy = true;
        w.refresh();
    }

    fn save(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.start(w);
        let design = self.collect(cx);
        let io = self.owner.read(cx).io.clone();
        let owner = self.owner.clone();
        cx.spawn_in(w, async move |this, cx| {
            let result = io
                .run(move |repo| {
                    repo.save_design(&design)?;
                    Ok(design)
                })
                .await;
            _ = cx.update(|w, cx| {
                match result {
                    Ok(design) => {
                        owner.update(cx, |s, cx| {
                            s.design = design;
                            cx.notify();
                        });
                        if let Ok(Some(id)) = this.read_with(cx, |s, _| s.dialog) {
                            w.close_dialog_by_id(id, cx);
                        }
                    }
                    Err(e) => {
                        _ = this.update(cx, |s, _| {
                            s.busy = false;
                            s.error = Some(e.to_string());
                        });
                    }
                }
                w.refresh();
            });
        })
        .detach();
    }

    fn select_cover(&mut self, path: Option<PathBuf>, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.start(w);
        let choose = path.is_none().then(|| cx.prompt_for_paths(file_options()));
        let library = Arc::clone(&self.owner.read(cx).library);
        cx.spawn_in(w, async move |this, cx| {
            let selected = match choose {
                Some(choose)=>choose.await,
                None=>Ok(Ok(path.map(|p|vec![p]))),
            };
            let result = match selected {
                Ok(Ok(Some(paths))) if !paths.is_empty() => {
                    cx.background_spawn(async move { library.load_cover(&paths[0]).map(Some) })
                        .await
                }
                Ok(Ok(_)) => Ok(None),
                _ => Err(Failure::Message(
                    "Arrastra una imagen al área de portada. El selector de archivos no está disponible.".into(),
                )),
            };
            _ = this.update_in(cx, |s, w, cx| {
                s.busy = false;
                match result {
                    Ok(Some(bytes)) => {
                        s.picture = Some(picture(&bytes));
                        s.draft.cover = Some(bytes);
                    }
                    Ok(None) => (),
                    Err(e) => s.error = Some(e.to_string()),
                }
                cx.notify();
                w.refresh();
            });
        })
        .detach();
    }

    fn sample(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.start(w);
        let pages = self.collect(cx).pages;
        let owner = self.owner.read(cx);
        let library = Arc::clone(&owner.library);
        let title = owner.book.read(cx).project().title().to_owned();
        let author = self.author.clone();
        cx.spawn_in(w, async move |this, cx| {
            let result = cx
                .background_spawn(async move { library.page_sample(&pages, &title, &author) })
                .await;
            _ = this.update_in(cx, |s, w, cx| {
                s.busy = false;
                w.refresh();
                match result {
                    Err(e) => s.error = Some(e.to_string()),
                    Ok(bytes) => {
                        let page = Arc::new(Image::from_bytes(ImageFormat::Png, bytes));
                        w.open_dialog(cx, move |d, w, _| {
                            d.title("Página de muestra")
                                .centered()
                                .w((w.viewport_size().width * 0.92).min(w.rem_size() * 36.))
                                .child(
                                    img(Arc::clone(&page))
                                        .object_fit(ObjectFit::Contain)
                                        .w_full()
                                        .h(w.viewport_size().height * 0.65),
                                )
                        });
                    }
                }
            });
        })
        .detach();
    }
}

fn choice<T: Clone + PartialEq + 'static>(
    cx: &Context<Designer>,
    label: &'static str,
    current: T,
    options: Vec<(T, String)>,
    set: fn(&mut Pages, T),
) -> AnyElement {
    let form = cx.weak_entity();
    let caption = options
        .iter()
        .find(|(value, _)| *value == current)
        .map(|(_, s)| s.clone())
        .unwrap_or_default();
    v_flex()
        .gap_1()
        .min_w_0()
        .flex_1()
        .child(div().text_sm().child(label))
        .child(
            Button::new(label)
                .outline()
                .w_full()
                .label(caption)
                .child(icon("chevron-down"))
                .dropdown_menu(move |menu, w, _| {
                    let mut menu = fit_menu(menu, w);
                    for (value, text) in &options {
                        let form = form.clone();
                        let value = value.clone();
                        menu = menu.item(
                            PopupMenuItem::new(text.clone())
                                .checked(value == current)
                                .on_click(move |_, w, cx| {
                                    _ = form.update(cx, |s, cx| {
                                        set(&mut s.draft.pages, value.clone());
                                        cx.notify();
                                    });
                                    w.refresh();
                                }),
                        );
                    }
                    menu
                }),
        )
        .into_any_element()
}

fn running() -> Vec<(RunningText, String)> {
    use RunningText::*;
    [
        (None, "Sin texto"),
        (Title, "Título"),
        (Author, "Autoría"),
        (Section, "Sección"),
        (Number, "Página"),
        (TitleNumber, "Título y página"),
        (AuthorNumber, "Autoría y página"),
    ]
    .map(|(v, s)| (v, s.into()))
    .to_vec()
}

impl Render for Designer {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let narrow = w.viewport_size().width / w.rem_size() < 29.;
        let p = &self.draft.pages;
        let row = || {
            h_flex()
                .w_full()
                .gap_3()
                .flex_none()
                .when(narrow, |v| v.flex_col().items_stretch())
        };
        let cover = h_flex()
            .id("cover-drop")
            .on_drop(cx.listener(|s, paths: &gpui_kit::ExternalPaths, w, cx| {
                if let [path] = paths.0.as_slice() {
                    s.select_cover(Some(path.clone()), w, cx);
                }
            }))
            .gap_3()
            .flex_none()
            .when_some(self.picture.clone(), |v, image| {
                v.child(
                    img(image)
                        .w(rems(3.5))
                        .h(rems(5.))
                        .object_fit(ObjectFit::Contain),
                )
            })
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(
                        h_flex()
                            .gap_1()
                            .child(
                                Button::new("pick-cover")
                                    .outline()
                                    .disabled(self.busy)
                                    .label(if self.picture.is_some() {
                                        "Cambiar portada"
                                    } else {
                                        "Elegir portada"
                                    })
                                    .on_click(
                                        cx.listener(|s, _, w, cx| s.select_cover(None, w, cx)),
                                    ),
                            )
                            .when(self.picture.is_some(), |v| {
                                v.child(tool("remove-cover", "x", "Quitar portada").on_click(
                                    cx.listener(|s, _, _, cx| {
                                        s.picture = None;
                                        s.draft.cover = None;
                                        cx.notify();
                                    }),
                                ))
                            }),
                    )
                    .child(div().text_size(tiny()).text_color(muted).child(
                        "Elige o arrastra un JPEG o PNG. Se guarda en el .lun para PDF y EPUB.",
                    )),
            );
        let mut fields = v_flex().gap_3().w_full().flex_none().child(cover);
        if self.pdf {
            let form = cx.weak_entity();
            let templates = Button::new("templates")
                .outline()
                .w_full()
                .label("Aplicar una plantilla")
                .child(icon("chevron-down"))
                .dropdown_menu(move |menu, w, _| {
                    let mut menu = fit_menu(menu, w);
                    for (name, template) in [
                        ("Novela", Pages::default()),
                        (
                            "Manuscrito para revisión",
                            Pages {
                                paper: Paper::A4,
                                margin_mm: 25,
                                points: 12,
                                leading_percent: 200,
                                justify: false,
                                header: RunningText::AuthorNumber,
                                footer: RunningText::None,
                                ..Pages::default()
                            },
                        ),
                        (
                            "Letra grande",
                            Pages {
                                points: 16,
                                family: "Sans".into(),
                                paragraph_gap: 6,
                                indent: false,
                                justify: false,
                                leading_percent: 150,
                                ..Pages::default()
                            },
                        ),
                    ] {
                        let form = form.clone();
                        menu = menu.item(PopupMenuItem::new(name).on_click(move |_, _, cx| {
                            _ = form.update(cx, |s, cx| {
                                s.draft.pages = template.clone();
                                cx.notify();
                            });
                        }));
                    }
                    menu
                });
            fields = fields
                .child(templates)
                .child(
                    row()
                        .child(choice(
                            cx,
                            "Papel",
                            p.paper,
                            [
                                (Paper::A5, "A5"),
                                (Paper::Trade, "6 × 9 pulgadas"),
                                (Paper::A4, "A4"),
                                (Paper::Letter, "Carta"),
                            ]
                            .map(|(v, s)| (v, s.into()))
                            .to_vec(),
                            |p, v| p.paper = v,
                        ))
                        .child(choice(
                            cx,
                            "Márgenes",
                            p.margin_mm,
                            [12, 15, 18, 20, 22, 25, 30]
                                .map(|v| (v, format!("{v} mm")))
                                .to_vec(),
                            |p, v| p.margin_mm = v,
                        )),
                )
                .child(
                    row()
                        .child(choice(
                            cx,
                            "Fuente",
                            p.family.clone(),
                            self.fonts.clone(),
                            |p, v| p.family = v,
                        ))
                        .child(choice(
                            cx,
                            "Tamaño",
                            p.points,
                            (8..=20).map(|v| (v, format!("{v} pt"))).collect(),
                            |p, v| p.points = v,
                        )),
                )
                .child(
                    row()
                        .child(choice(
                            cx,
                            "Interlineado",
                            p.leading_percent,
                            [100, 115, 125, 135, 145, 150, 175, 200]
                                .map(|v| (v, format!("{v} %")))
                                .to_vec(),
                            |p, v| p.leading_percent = v,
                        ))
                        .child(choice(
                            cx,
                            "Entre párrafos",
                            p.paragraph_gap,
                            [0, 3, 6, 9, 12, 18]
                                .map(|v| (v, format!("{v} pt")))
                                .to_vec(),
                            |p, v| p.paragraph_gap = v,
                        )),
                )
                .child(
                    row()
                        .child(
                            Checkbox::new("indent")
                                .checked(p.indent)
                                .label("Sangría inicial")
                                .on_change(cx.listener(|s, v, _, cx| {
                                    s.draft.pages.indent = *v;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Checkbox::new("justify")
                                .checked(p.justify)
                                .label("Justificar texto")
                                .on_change(cx.listener(|s, v, _, cx| {
                                    s.draft.pages.justify = *v;
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    row()
                        .child(choice(cx, "Cabecera", p.header, running(), |p, v| {
                            p.header = v
                        }))
                        .child(choice(cx, "Pie de página", p.footer, running(), |p, v| {
                            p.footer = v
                        })),
                )
                .child(
                    Button::new("advanced")
                        .ghost()
                        .selected(self.advanced)
                        .label("Avanzado · CSS y HTML")
                        .child(icon("chevron-down"))
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.advanced = !s.advanced;
                            cx.notify();
                        })),
                )
                .when(self.advanced, |v| {
                    v.child(
                        div()
                            .text_sm()
                            .child("CSS del PDF · h1, h2, p, .autor, .intro, header, footer"),
                    )
                    .child(
                        Textarea::new(&self.css)
                            .aria_label("CSS del PDF")
                            .h(rems(5.))
                            .text_sm(),
                    )
                    .child(
                        div()
                            .text_sm()
                            .child("HTML bajo la autoría · p, em, strong, u, s, br/"),
                    )
                    .child(
                        Textarea::new(&self.intro)
                            .aria_label("HTML inicial")
                            .h(rems(4.))
                            .text_sm(),
                    )
                });
        }
        v_flex()
            .w_full()
            .id("design-fields")
            .overflow_y_scrollbar()
            .max_h((w.viewport_size().height - w.rem_size() * 11.).max(w.rem_size() * 3.))
            .pr_2()
            .child(fields)
    }
}
