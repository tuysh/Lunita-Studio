//! A working outline and output details, with the destination and byline kept
//! out of the portable manuscript. The book design belongs to the story.
mod design;
use super::*;
use crate::theme;
use gpui_kit::{
    WeakEntity,
    component::{Selectable, checkbox::Checkbox, input::InputEvent, tooltip::Tooltip},
    uniform_list,
};
use lunita_domain::Project;

const FORMATS: [(Output, &str, &str, &str); 6] = [
    (
        Output::Docx,
        "DOCX",
        "file-text",
        "Para editar en Word o LibreOffice (.docx).",
    ),
    (
        Output::Pdf,
        "PDF",
        "file-text",
        "Libro paginado para leer o imprimir.",
    ),
    (
        Output::Epub,
        "EPUB",
        "book-open",
        "Libro electrónico con índice (.epub).",
    ),
    (
        Output::Html,
        "HTML",
        "file-code",
        "Para leer en un navegador (.html).",
    ),
    (
        Output::Markdown,
        "Markdown",
        "hash",
        "Texto con marcas de formato (.md).",
    ),
    (
        Output::Plain,
        "TXT",
        "pilcrow",
        "Solo el texto, sin formato (.txt).",
    ),
];

fn format_name(format: Output) -> &'static str {
    match format {
        Output::Docx => "Word",
        Output::Pdf => "PDF",
        Output::Epub => "EPUB",
        Output::Html => "Web",
        Output::Markdown => "Markdown",
        Output::Plain => "Texto",
    }
}

fn destination(dir: &Path, value: &str) -> PathBuf {
    let file = dir.join(value.trim());
    if value.trim().is_empty() || value.trim_end().ends_with('/') {
        file
    } else {
        file.parent().unwrap_or(dir).to_path_buf()
    }
}

struct Row {
    title: String,
    depth: usize,
    folder: bool,
    words: usize,
}
pub(super) struct Preview {
    title: String,
    versions: [Rc<Vec<Row>>; 2],
    total: usize,
}

impl Preview {
    pub(super) fn new(project: &Project) -> Self {
        let mut config = Edition::new(Output::Docx);
        let versions = [false, true].map(|show| {
            config.scene_titles = show;
            Rc::new(
                config
                    .sections(project)
                    .into_iter()
                    .enumerate()
                    .map(|(i, s)| Row {
                        title: s
                            .heading
                            .map(str::to_string)
                            .unwrap_or_else(|| format!("Sección {}", number(i + 1))),
                        depth: s.depth,
                        folder: s.node.is_folder(),
                        words: s.node.words,
                    })
                    .collect::<Vec<_>>(),
            )
        });
        Self {
            title: project.title().to_owned(),
            total: versions[1].iter().map(|r| r.words).sum(),
            versions,
        }
    }

    fn outline(&self, show: bool, cx: &App) -> impl IntoElement + use<> {
        let t = cx.theme();
        let rows = Rc::clone(&self.versions[usize::from(show)]);
        let size = rows.len();
        let list = uniform_list("publish-rows", size, move |range, _, cx| {
            let t = cx.theme();
            range
                .map(|i| {
                    let row = &rows[i];
                    h_flex()
                        .id(("publish-row", i))
                        .role(Role::Label)
                        .aria_label(row.title.clone())
                        .test_support()
                        .gap_2()
                        .w_full()
                        .h(rems(1.9))
                        .text_sm()
                        .pl(rems(0.8 + row.depth.saturating_sub(1).min(3) as f32 * 0.65))
                        .pr_3()
                        .when(row.folder, |v| v.font_weight(FontWeight::SEMIBOLD))
                        .child(
                            icon(if row.folder { "folder" } else { "file-text" })
                                .size_3p5()
                                .flex_none()
                                .text_color(t.muted_foreground),
                        )
                        .child(div().flex_1().min_w_0().truncate().child(row.title.clone()))
                        .when(row.words > 0, |v| {
                            v.child(
                                div()
                                    .text_size(tiny())
                                    .text_color(t.muted_foreground)
                                    .child(number(row.words)),
                            )
                        })
                })
                .collect::<Vec<_>>()
        })
        .flex_1()
        .min_h_0();
        v_flex()
            .rounded_lg()
            .overflow_hidden()
            .border_1()
            .border_color(t.border)
            .bg(t.sidebar)
            .w(rems(20.))
            .flex_none()
            .h_full()
            .child(
                v_flex()
                    .flex_none()
                    .gap_1()
                    .px_4()
                    .py_3()
                    .border_b_1()
                    .border_color(t.border)
                    .child(
                        div()
                            .font_family(theme::PROSE)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_xl()
                            .truncate()
                            .child(self.title.clone()),
                    )
                    .child(
                        div()
                            .text_size(tiny())
                            .text_color(t.muted_foreground)
                            .child(format!(
                                "{} · {}",
                                if size == 1 {
                                    "1 sección".into()
                                } else {
                                    format!("{} secciones", number(size))
                                },
                                word_label(self.total)
                            )),
                    ),
            )
            .child(list)
    }
}

fn choose(
    state: &Entity<Edition>,
    target: &Entity<InputState>,
    kind: Output,
    w: &mut Window,
    cx: &mut App,
) {
    state.update(cx, |s, _| s.format = kind);
    target.update(cx, |input, cx| {
        let mut file = PathBuf::from(input.value().as_ref());
        if file.file_name().is_none() {
            return;
        }
        if file.extension().is_some_and(|ext| {
            FORMATS
                .iter()
                .any(|(f, ..)| ext.eq_ignore_ascii_case(extension(*f)))
        }) {
            file.set_extension(extension(kind));
        } else {
            file = add_extension(file, extension(kind));
        }
        input.set_value(file.display().to_string(), w, cx);
    });
    w.refresh();
}

pub(super) fn show(
    owner: WeakEntity<Studio>,
    preview: Preview,
    initial: Option<Edition>,
    dir: PathBuf,
    w: &mut Window,
    cx: &mut App,
) {
    let initial = initial.unwrap_or_else(|| Edition::new(Output::Docx));
    let clean = preview.title.replace(['/', '\\', '\n', '\r', '\0'], "-");
    let file = format!("{clean}.{}", extension(initial.format));
    let target = cx.new(|cx| InputState::new(w, cx).default_value(file));
    let author = cx.new(|cx| {
        InputState::new(w, cx)
            .placeholder("Nombre o seudónimo (opcional)")
            .default_value(initial.author.clone())
    });
    let state = cx.new(|_| initial);
    let error = cx.new(|_| None::<String>);
    // The chooser can return an absolute path. Keep the destination in sync
    // with both that path and edits to the name from the keyboard.
    let issue = error.clone();
    w.subscribe(&target, cx, move |_, event: &InputEvent, w, cx| {
        if matches!(event, InputEvent::Change) {
            issue.update(cx, |message, _| *message = None);
            w.refresh();
        }
    })
    .detach();
    w.open_dialog(cx, move |d, w, cx| {
        let area = content_size(w);
        let width = area.width / w.rem_size();
        let height = area.height / w.rem_size();
        let dual = width >= 50. && height >= 34.;
        let short = height < 34.;
        let minimal = height <= 16.;
        let gap = if minimal { 0.22 } else { 0.4 };
        let narrow = width < 42.;
        let config = state.read(cx);
        let chosen = config.format;
        let titles = config.scene_titles;
        let count = preview.versions[usize::from(titles)].len();
        let t = cx.theme();
        let muted = t.muted_foreground;
        let folder = destination(&dir, &target.read(cx).value());
        let location = format!(
            "Carpeta · {}",
            folder
                .file_name()
                .unwrap_or(folder.as_os_str())
                .to_string_lossy()
        );
        let selected = FORMATS.iter().find(|f| f.0 == chosen).unwrap();
        let formats = if narrow {
            let change = state.clone();
            let file = target.clone();
            Button::new("publish-format")
                .outline()
                .when(minimal, |b| b.small())
                .w_full()
                .label(format_name(chosen))
                .icon(icon(selected.2))
                .child(icon("chevron-down"))
                .dropdown_menu(move |menu, w, _| {
                    let mut menu = fit_menu(menu, w);
                    for (kind, _, _, _) in FORMATS {
                        let change = change.clone();
                        let file = file.clone();
                        menu = menu.item(
                            PopupMenuItem::new(format_name(kind))
                                .checked(kind == chosen)
                                .on_click(move |_, w, cx| choose(&change, &file, kind, w, cx)),
                        );
                    }
                    menu
                })
                .into_any_element()
        } else {
            let mut row = h_flex().gap_2().w_full().flex_none();
            for (kind, id, symbol, hint) in FORMATS {
                let change = state.clone();
                let file = target.clone();
                row = row.child(
                    Button::new(id)
                        .outline()
                        .selected(kind == chosen)
                        .aria_selected(kind == chosen)
                        .accessibility_label(format_name(kind))
                        .tooltip(hint)
                        .flex_1()
                        .min_w_0()
                        .h(rems(if minimal {
                            1.5
                        } else if short {
                            2.
                        } else {
                            2.75
                        }))
                        .when(chosen == kind, |b| {
                            b.bg(t.sidebar_accent)
                                .text_color(t.sidebar_accent_foreground)
                                .border_color(t.primary)
                        })
                        .when(dual && width >= 54., |b| b.icon(icon(symbol)))
                        .label(format_name(kind))
                        .on_click(move |_, w, cx| choose(&change, &file, kind, w, cx)),
                );
            }
            row.into_any_element()
        };
        let check = state.clone();
        let designer = matches!(chosen, Output::Pdf | Output::Epub);
        let design_owner = owner.clone();
        let signature = author.clone();
        let mut design_button = designer.then(|| {
            Button::new("open-design")
                .outline()
                .when(minimal, |b| b.small())
                .w_full()
                .label(if minimal {
                    "Diseño…"
                } else if chosen == Output::Pdf {
                    "Portada y páginas…"
                } else {
                    "Portada del libro…"
                })
                .on_click(move |_, w, cx| {
                    if let Some(studio) = design_owner.upgrade() {
                        design::show(
                            studio,
                            chosen,
                            signature.read(cx).value().to_string(),
                            w,
                            cx,
                        );
                    }
                })
        });
        // At high zoom the cover button shares the format row, so the
        // file name stays visible above the fixed dialog footer.
        let formats = if minimal
            && narrow
            && let Some(button) = design_button.take()
        {
            h_flex()
                .w_full()
                .gap_2()
                .child(div().flex_1().min_w_0().child(formats))
                .child(div().flex_1().min_w_0().child(button))
                .into_any_element()
        } else {
            formats
        };
        let fields = v_flex()
            .gap(rems(if short { gap } else { 0.85 }))
            .flex_1()
            .min_w_0()
            .when(height >= 21. && !designer, |v| {
                v.child(div().text_sm().text_color(muted).child(selected.3))
            })
            .when_some(design_button, |v, button| v.child(button))
            .child(
                v_flex()
                    .gap_1()
                    .when(!short, |v| {
                        v.child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .child("Autoría"),
                        )
                    })
                    .child(
                        Input::new(&author)
                            .aria_label("Autoría")
                            .when(minimal, |v| v.small()),
                    ),
            )
            .child(
                Checkbox::new("scene-titles")
                    .label("Incluir títulos de escena")
                    .checked(titles)
                    .on_change(move |v, w, cx| {
                        check.update(cx, |c, _| c.scene_titles = *v);
                        w.refresh();
                    }),
            )
            .child(div().id("publish-destination").child(path_field(
                "Guardar en",
                &target,
                false,
                &dir,
                &error,
                short,
            )))
            .when(!minimal, |v| {
                v.child(
                    div()
                        .id("export-folder")
                        .role(Role::Label)
                        .aria_label(location.clone())
                        .test_support()
                        .text_size(tiny())
                        .text_color(muted)
                        .truncate()
                        .child(location)
                        .tooltip(move |w, cx| {
                            Tooltip::new(folder.display().to_string()).build(w, cx)
                        }),
                )
            })
            .when(!dual && !short, |v| {
                v.child(div().text_sm().truncate().child(format!(
                    "{} · {}",
                    preview.title,
                    word_label(preview.total)
                )))
            });
        let name = target.clone();
        let byline = author.clone();
        let config = state.clone();
        let dir = dir.clone();
        let owner = owner.clone();
        let notice = error.clone();
        d.title("Exportar manuscrito")
            .centered()
            .w((w.rem_size()
                * if dual {
                    53.
                } else if narrow {
                    35.
                } else {
                    40.
                })
            .min(w.viewport_size().width * 0.94))
            .child(
                v_flex()
                    .gap(rems(if short { gap } else { 1. }))
                    .w_full()
                    .flex_none()
                    .child(formats)
                    .child(
                        h_flex()
                            .items_stretch()
                            .gap_5()
                            .w_full()
                            .flex_none()
                            .when(dual, |v| v.h(rems(18.8)).child(preview.outline(titles, cx)))
                            .child(fields),
                    )
                    .when(height >= 26., |v| {
                        v.child(div().text_size(tiny()).text_color(muted).child(
                        "Las notas, los comentarios y la investigación quedan fuera del archivo.",
                    ))
                    })
                    .when(count == 0, |v| {
                        v.child(
                            div().text_sm().text_color(t.danger).child(
                                "Marca «Incluir al exportar» en el Inspector de una escena.",
                            ),
                        )
                    })
                    .when_some(error.read(cx).clone(), |v, msg| {
                        v.child(div().text_sm().text_color(t.danger).child(msg))
                    }),
            )
            .footer(
                h_flex().w_full().justify_end().child(
                    DialogFooter::new()
                        .flex_none()
                        .items_center()
                        .h(rems(2.))
                        .child(div().flex_none().w(rems(6.)).h_full().child(
                            DialogClose::new().trigger(|b| b.outline().w_full().label("Cancelar")),
                        ))
                        .child(
                            div()
                                .flex_none()
                                .w(rems(if narrow { 8.5 } else { 10. }))
                                .h_full()
                                .child(
                                    DialogAction::new().child(
                                        Button::new("compile-book")
                                            .primary()
                                            .w_full()
                                            .disabled(count == 0)
                                            .label("Exportar"),
                                    ),
                                ),
                        ),
                ),
            )
            .on_ok(move |_, w, cx| {
                if count == 0 {
                    return false;
                }
                let result = (|| -> Result<()> {
                    let file = resolve(&dir, &name.read(cx).value())?;
                    let mut edition = config.read(cx).clone();
                    edition.author = byline.read(cx).value().trim().to_string();
                    let path = add_extension(file, extension(edition.format));
                    let request = Request {
                        operation: Operation::Compile,
                        path,
                        source: None,
                        edition,
                        story: None,
                    };
                    owner
                        .update(cx, |s, cx| s.submit(request, w, cx))
                        .map_err(|_| Failure::Disconnected)?
                })();
                if let Err(problem) = result {
                    notice.update(cx, |v, _| *v = Some(problem.to_string()));
                    w.refresh();
                    return false;
                }
                true
            })
    });
}
