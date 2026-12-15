mod binder;
mod inspector;
use inspector::Inspector;
mod forms;
use crate::{
    editor::{Command, Editor, Event},
    theme,
    widgets::*,
};
use binder::Binder;
use forms::Field;
use gpui_kit::{
    App, Entity, Focusable, KeyBinding, Subscription, Task, Window, actions,
    component::{
        ActiveTheme, Disableable, Selectable,
        button::{Button, ButtonVariants},
        h_flex, v_flex,
    },
    div, img,
    prelude::*,
};
use lunita_application::{
    Opened, Preferences, Result, SaveState, SharedLibrary, Worker, Workspace,
};
use lunita_domain::{Id, Mark};
use std::{path::PathBuf, time::Duration};

actions!(
    studio,
    [
        Save,
        Quit,
        NextScene,
        PreviousScene,
        ToggleTheme,
        FocusMode,
        NewScene,
        NewFolder,
        ToggleBinder,
        FocusTree
    ]
);

pub(super) fn bind(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-n", NewScene, Some("Studio")),
        KeyBinding::new("ctrl-alt-n", NewFolder, Some("Studio")),
        KeyBinding::new("ctrl-shift-b", ToggleBinder, Some("Studio")),
        KeyBinding::new("f6", FocusTree, Some("Studio")),
        KeyBinding::new("ctrl-s", Save, Some("Studio")),
        KeyBinding::new("ctrl-q", Quit, Some("Studio")),
        KeyBinding::new("ctrl-w", Quit, Some("Studio")),
        KeyBinding::new("ctrl-pagedown", NextScene, Some("Studio")),
        KeyBinding::new("ctrl-pageup", PreviousScene, Some("Studio")),
        KeyBinding::new("ctrl-shift-l", ToggleTheme, Some("Studio")),
        KeyBinding::new("f11", FocusMode, Some("Studio")),
    ]);
}

pub(super) struct Session {
    path: PathBuf,
    workspace: Workspace,
    io: Worker,
}
impl Session {
    pub(super) fn from_file(opened: Opened) -> Result<Self> {
        Ok(Self {
            path: opened.path,
            workspace: Workspace::new(opened.project, opened.active, opened.body),
            io: Worker::start(opened.repository)?,
        })
    }
}

pub(super) struct Studio {
    book: Entity<Workspace>,
    io: Worker,
    library: SharedLibrary,
    path: PathBuf,
    editor: Entity<Editor>,
    binder: Binder,
    inspector: Inspector,
    prefs: Preferences,
    _subscriptions: Vec<Subscription>,
    save_timer: Option<Task<()>>,
    load_task: Option<Task<()>>,
    closing: bool,
    focus_mode: bool,
    notice: Option<String>,
}

impl Studio {
    pub(super) fn new(
        library: SharedLibrary,
        session: Session,
        mut prefs: Preferences,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let Session {
            path,
            workspace,
            io,
        } = session;
        prefs.remember(path.clone());
        window.set_window_title(&format!("{} · Lunita Studio", workspace.project().title()));
        let book = cx.new(|_| workspace);
        let editor = cx.new(|cx| Editor::new(book.clone(), prefs.clone(), cx));
        let binder = Binder::new(book.read(cx), cx);
        let inspector = Inspector::new(&book, false, window, cx);
        let sub = cx.subscribe_in(&editor, window, |this, _, event, w, cx| match event {
            Event::Edited => this.changed(w, cx),
            Event::Rename => {
                let id = this.book.read(cx).selected();
                if !id.is_root() {
                    this.prompt(Field::Rename(id), w, cx)
                }
            }
            Event::Focused | Event::Selection => cx.notify(),
        });
        editor.focus_handle(cx).focus(window, cx);
        let mut view = Self {
            book,
            editor,
            binder,
            inspector,
            io,
            library,
            path,
            prefs,
            _subscriptions: vec![sub],
            save_timer: None,
            closing: false,
            load_task: None,
            focus_mode: false,
            notice: None,
        };
        view.save_preferences(cx);
        view
    }

    fn save_preferences(&mut self, cx: &mut Context<Self>) {
        let library = std::sync::Arc::clone(&self.library);
        let prefs = self.prefs.clone();
        cx.background_spawn(async move {
            if let Err(err) = library.save_preferences(&prefs) {
                eprintln!("{err}");
            }
        })
        .detach();
    }

    fn changed(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.save_timer = Some(cx.spawn_in(w, async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(500))
                .await;
            _ = this.update_in(cx, |s, w, cx| s.save(w, cx));
        }));
        cx.notify();
    }
    fn save(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(batch) = self.book.update(cx, |book, _| book.begin_save()) else {
            return;
        };
        let revision = batch.revision;
        let captured = !batch.captures.is_empty();
        let io = self.io.clone();
        let book = self.book.clone();
        cx.spawn_in(w, async move |this, cx| {
            let result = io.run(move |repo| repo.save(&batch)).await;
            _ = this.update_in(cx, |s, w, cx| {
                if s.book != book {
                    return;
                }
                let failed = result.is_err();
                book.update(cx, |b, _| b.finish_save(revision, result));
                if !failed && captured && s.inspector.history {
                    s.read_versions(w, cx);
                }
                if failed {
                    s.closing = false;
                } else if s.closing {
                    if book.read(cx).is_dirty() {
                        s.save(w, cx);
                    } else {
                        w.remove_window();
                    }
                } else if book.read(cx).is_dirty() {
                    s.changed(w, cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    pub(super) fn should_close(&mut self, w: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.book.read(cx).is_dirty() {
            return true;
        }
        self.closing = true;
        self.save(w, cx);
        false
    }
    fn select(&mut self, id: Id, w: &mut Window, cx: &mut Context<Self>) {
        let Ok(request) = self.book.update(cx, |b, _| b.select(id)) else {
            return;
        };
        self.binder.reveal(id, self.book.read(cx));
        self.sync_inspector(w, cx);
        self.editor.update(cx, |e, cx| e.show(id, cx));
        self.editor.focus_handle(cx).focus(w, cx);
        self.notice = None;
        self.load_task = None;
        if let Some(load) = request {
            let io = self.io.clone();
            self.load_task = Some(cx.spawn_in(w, async move |this, cx| {
                let result = io.run(move |repo| repo.load(id)).await;
                _ = this.update_in(cx, |s, _, cx| {
                    if !s.book.read(cx).is_current(load) {
                        return;
                    }
                    match result {
                        Ok(body) => {
                            s.book.update(cx, |b, _| b.loaded(load, body));
                            s.editor.update(cx, |e, cx| e.show(id, cx));
                        }
                        Err(err) => s.notice = Some(err.to_string()),
                    }
                    cx.notify();
                });
            }));
        }
        cx.notify();
    }
    fn adjacent(&mut self, forward: bool, w: &mut Window, cx: &mut Context<Self>) {
        let b = self.book.read(cx);
        let p = b.project();
        let root = p.root(b.selected()).unwrap_or(Id::MANUSCRIPT);
        let ids = p.subtree(root);
        let ix = ids
            .iter()
            .position(|id| *id == b.selected())
            .unwrap_or_default();
        let next = if forward {
            ids[ix + 1..]
                .iter()
                .find(|id| !p.node(**id).unwrap().is_folder())
        } else {
            ids[..ix]
                .iter()
                .rev()
                .find(|id| !p.node(**id).unwrap().is_folder())
        };
        if let Some(&id) = next {
            self.select(id, w, cx);
        }
    }
    fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.prefs.dark = !self.prefs.dark;
        theme::apply(&self.prefs, cx);
        self.editor.update(cx, |e, cx| e.configure(&self.prefs, cx));
        self.save_preferences(cx);
        cx.notify();
    }
    fn composition(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.focus_mode = !self.focus_mode;
        self.editor.focus_handle(cx).focus(w, cx);
        cx.notify();
    }

    fn edit_tool(
        &self,
        command: Command,
        id: &'static str,
        label: &'static str,
        cx: &Context<Self>,
    ) -> Button {
        let draft = self.book.read(cx).current();
        let selected =
            matches!(command,Command::Toggle(mark) if draft.is_some_and(|d|d.style().has(mark)));
        let disabled = draft.is_none_or(|d| match command {
            Command::Undo => !d.has_undo(),
            Command::Redo => !d.has_redo(),
            _ => false,
        });
        tool(id, id, label)
            .selected(selected)
            .disabled(disabled)
            .on_click(cx.listener(move |s, _, w, cx| {
                s.editor.update(cx, |e, cx| e.command(command, w, cx))
            }))
    }

    fn toolbar(&self, cx: &Context<Self>) -> impl IntoElement {
        h_flex()
            .w_full()
            .flex_none()
            .h_12()
            .px_4()
            .gap_1()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                tool("back", "chevron-left", "Anterior · Ctrl+Re Pág")
                    .on_click(cx.listener(|s, _, w, cx| s.adjacent(false, w, cx))),
            )
            .child(
                tool("next", "chevron-right", "Siguiente · Ctrl+Av Pág")
                    .on_click(cx.listener(|s, _, w, cx| s.adjacent(true, w, cx))),
            )
            .child(div().flex_1())
            .child(self.edit_tool(Command::Undo, "undo-2", "Deshacer · Ctrl+Z", cx))
            .child(self.edit_tool(Command::Redo, "redo-2", "Rehacer · Ctrl+Mayús+Z", cx))
            .child(rule(cx))
            .child(self.edit_tool(Command::Toggle(Mark::Bold), "bold", "Negrita · Ctrl+B", cx))
            .child(self.edit_tool(
                Command::Toggle(Mark::Italic),
                "italic",
                "Cursiva · Ctrl+I",
                cx,
            ))
            .child(self.edit_tool(
                Command::Toggle(Mark::Underline),
                "underline",
                "Subrayado · Ctrl+U",
                cx,
            ))
            .child(self.edit_tool(
                Command::Toggle(Mark::Strike),
                "strikethrough",
                "Tachado",
                cx,
            ))
            .child(self.edit_tool(
                Command::Toggle(Mark::Highlight),
                "highlighter",
                "Resaltar",
                cx,
            ))
            .child(div().flex_1())
            .child(
                tool(
                    "dark",
                    if self.prefs.dark { "sun" } else { "moon" },
                    "Cambiar tema · Ctrl+Mayús+L",
                )
                .on_click(cx.listener(|s, _, _, cx| s.toggle_theme(cx))),
            )
            .child(
                tool("focus", "maximize", "Concentración · F11")
                    .on_click(cx.listener(|s, _, w, cx| s.composition(w, cx))),
            )
    }

    fn save_status(&self, cx: &Context<Self>) -> Button {
        let (icon, label) = match self.book.read(cx).state() {
            SaveState::Saved => ("check-check", "Guardado"),
            SaveState::Modified => ("pencil", "Modificado"),
            SaveState::Saving => ("save", "Guardando…"),
            SaveState::Error(_) => ("alert-circle", "Reintentar"),
        };
        Button::new("save")
            .ghost()
            .icon(crate::widgets::icon(icon))
            .label(label)
            .tooltip(format!("Guardar · Ctrl+S\n{}", self.path.display()))
            .on_click(cx.listener(|s, _, w, cx| s.save(w, cx)))
    }
    fn footer(&self, cx: &Context<Self>) -> impl IntoElement {
        let b = self.book.read(cx);
        let words = b.current().map_or(0, |d| d.body().words());
        h_flex()
            .w_full()
            .h_10()
            .flex_none()
            .px_4()
            .gap_3()
            .text_size(tiny())
            .border_t_1()
            .border_color(cx.theme().border)
            .text_color(cx.theme().muted_foreground)
            .child(img("lunita.svg").size_5())
            .child(b.project().title().to_owned())
            .child(div().flex_1())
            .child(format!("{} palabras", number(words)))
            .child(div().flex_1())
            .child(self.save_status(cx))
    }
}

impl Render for Studio {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let error = match self.book.read(cx).state() {
            SaveState::Error(err) => Some(err.to_string()),
            _ => self.notice.clone(),
        };
        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .font_family(theme::UI)
            .key_context("Studio")
            .on_action(
                cx.listener(|s, _: &NewScene, w, cx| s.add_here(lunita_domain::Kind::Text, w, cx)),
            )
            .on_action(
                cx.listener(|s, _: &NewFolder, w, cx| {
                    s.add_here(lunita_domain::Kind::Folder, w, cx)
                }),
            )
            .on_action(cx.listener(|s, _: &ToggleBinder, w, cx| {
                s.prefs.binder = !s.prefs.binder;
                s.editor.focus_handle(cx).focus(w, cx);
                s.save_preferences(cx);
                cx.notify();
            }))
            .on_action(cx.listener(|s, _: &FocusTree, w, cx| {
                s.prefs.binder = true;
                s.focus_mode = false;
                s.binder.focus.focus(w, cx);
                cx.notify();
            }))
            .on_action(cx.listener(|s, _: &Save, w, cx| s.save(w, cx)))
            .on_action(cx.listener(|s, _: &Quit, w, cx| {
                if s.should_close(w, cx) {
                    w.remove_window();
                }
            }))
            .on_action(cx.listener(|s, _: &NextScene, w, cx| s.adjacent(true, w, cx)))
            .on_action(cx.listener(|s, _: &PreviousScene, w, cx| s.adjacent(false, w, cx)))
            .on_action(cx.listener(|s, _: &ToggleTheme, _, cx| s.toggle_theme(cx)))
            .on_action(cx.listener(|s, _: &FocusMode, w, cx| s.composition(w, cx)))
            .when_some(error, |v, msg| {
                v.child(
                    h_flex()
                        .px_4()
                        .gap_4()
                        .text_sm()
                        .text_color(cx.theme().danger)
                        .child(msg)
                        .child(self.save_status(cx)),
                )
            })
            .child(
                h_flex()
                    .items_stretch()
                    .flex_1()
                    .min_h_0()
                    .when(!self.focus_mode && self.prefs.binder, |row| {
                        row.child(self.tree(w, cx))
                    })
                    .child(
                        v_flex()
                            .h_full()
                            .flex_1()
                            .min_w_0()
                            .when(!self.focus_mode, |v| v.child(self.toolbar(cx)))
                            .child(div().flex_1().min_h_0().child(self.editor.clone()))
                            .when(!self.focus_mode, |v| v.child(self.footer(cx))),
                    )
                    .when(!self.focus_mode && self.prefs.inspector, |row| {
                        row.child(self.panel(cx))
                    }),
            )
    }
}
