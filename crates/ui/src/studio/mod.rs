mod binder;
mod split;
use split::Split;
mod chrome;
mod panels;
mod plan;
use panels::Side;
use plan::{Mode, Plan};
mod inspector;
use inspector::Inspector;
pub(crate) mod files;
mod finder;
mod forms;
use crate::{
    editor::{Command, Editor},
    settings::SettingsWriter,
    theme,
    widgets::*,
};
use binder::Binder;
use files::{Files, Operation};
use finder::Scope;
use gpui_kit::{
    App, Entity, Focusable, KeyBinding, Subscription, Task, Window, actions,
    component::{ActiveTheme, Disableable, Selectable, button::Button, v_flex},
    prelude::*,
};
use lunita_application::{Opened, Preferences, Result, SharedLibrary, Worker, Workspace};
use lunita_domain::Id;
use std::{path::PathBuf, time::Duration};

actions!(
    studio,
    [
        Save,
        Quit,
        ReturnHome,
        NextScene,
        PreviousScene,
        ToggleTheme,
        FocusMode,
        NewScene,
        NewFolder,
        ToggleBinder,
        FocusTree,
        ToggleInspector,
        Write,
        Cards,
        Outline,
        ZoomIn,
        ZoomOut,
        ZoomReset,
        EndFocus,
        OpenProject,
        NewProject,
        ImportBook,
        SaveCopy,
        Compile,
        QuickSearch,
        FindText,
        ReplaceText,
        ToggleSplit,
        OtherPane
    ]
);

pub(super) fn bind(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-shift-w", ReturnHome, Some("Studio")),
        KeyBinding::new("ctrl-alt-d", ToggleSplit, Some("Studio")),
        KeyBinding::new("f8", OtherPane, Some("Studio")),
        KeyBinding::new("ctrl-k", QuickSearch, Some("Studio")),
        KeyBinding::new("ctrl-f", FindText, Some("Studio")),
        KeyBinding::new("ctrl-h", ReplaceText, Some("Studio")),
        KeyBinding::new("ctrl-o", OpenProject, Some("Studio")),
        KeyBinding::new("ctrl-shift-n", NewProject, Some("Studio")),
        KeyBinding::new("ctrl-shift-o", ImportBook, Some("Studio")),
        KeyBinding::new("ctrl-shift-s", SaveCopy, Some("Studio")),
        KeyBinding::new("ctrl-shift-e", Compile, Some("Studio")),
        KeyBinding::new("ctrl-1", Write, Some("Studio")),
        KeyBinding::new("ctrl-2", Cards, Some("Studio")),
        KeyBinding::new("ctrl-3", Outline, Some("Studio")),
        KeyBinding::new("f7", ToggleInspector, Some("Studio")),
        KeyBinding::new("ctrl-=", ZoomIn, Some("Studio")),
        KeyBinding::new("ctrl-+", ZoomIn, Some("Studio")),
        KeyBinding::new("ctrl--", ZoomOut, Some("Studio")),
        KeyBinding::new("ctrl-0", ZoomReset, Some("Studio")),
        KeyBinding::new("escape", EndFocus, Some("Studio")),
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

pub(super) struct Home(pub Preferences);
impl gpui_kit::EventEmitter<Home> for Studio {}

pub(super) struct Studio {
    writer: SettingsWriter,
    going_home: bool,
    book: Entity<Workspace>,
    io: Worker,
    library: SharedLibrary,
    path: PathBuf,
    editor: Entity<Editor>,
    split: Option<Split>,
    binder: Binder,
    inspector: Inspector,
    plan: Plan,
    priority: Side,
    force_panel: bool,
    resizing: bool,
    prefs: Preferences,
    _subscriptions: Vec<Subscription>,
    save_timer: Option<Task<()>>,
    load_task: Option<Task<()>>,
    jump: Option<(Id, lunita_domain::Selection)>,
    closing: bool,
    focus_mode: bool,
    files: Files,
    notice: Option<String>,
}

impl Studio {
    pub(super) fn new(
        library: SharedLibrary,
        session: Session,
        writer: SettingsWriter,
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
        let resume = prefs
            .bookmark(&path)
            .filter(|b| book.read(cx).project().node(b.active).is_some())
            .cloned();
        let binder = Binder::new(
            book.read(cx),
            resume.as_ref().map(|b| b.expanded.as_slice()),
            cx,
        );
        let inspector = Inspector::new(&book, false, window, cx);
        let hooks = Self::track_editor(&editor, window, cx);
        editor.focus_handle(cx).focus(window, cx);
        let mut view = Self {
            going_home: false,
            writer,
            book,
            editor,
            binder,
            inspector,
            plan: Plan::new(cx),
            priority: Side::Left,
            force_panel: false,
            resizing: false,
            io,
            library,
            path,
            prefs,
            _subscriptions: hooks,
            split: None,
            save_timer: None,
            closing: false,
            load_task: None,
            jump: None,
            focus_mode: false,
            files: Files::default(),
            notice: None,
        };
        if let Some(place) = resume {
            if place.active != view.book.read(cx).selected() {
                view.select(place.active, window, cx);
            }
            view.editor
                .update(cx, |e, cx| e.resume_at(place.selection, cx));
        }
        view.remember_place(cx);
        view.save_preferences(cx);
        view
    }

    fn save_preferences(&mut self, cx: &mut Context<Self>) {
        self.writer.save(&self.prefs, cx);
    }

    fn remember_place(&mut self, cx: &App) {
        let workspace = self.book.read(cx);
        let project = workspace.project();
        self.prefs.update_bookmark(lunita_application::Bookmark {
            path: self.path.clone(),
            title: project.title().to_owned(),
            goal: project.goal(),
            words: project.words(),
            active: workspace.selected(),
            selection: self.editor.read(cx).position(),
            expanded: self.binder.expanded.iter().copied().collect(),
        });
    }

    fn home(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.closing || self.files.active {
            self.notice = Some("Espera a que termine la operación actual.".into());
            cx.notify();
            return;
        }
        self.going_home = true;
        if self.should_close(w, cx) {
            cx.emit(Home(self.prefs.clone()));
        }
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
                if s.files.active {
                    s.advance_files(failed, w, cx);
                } else if failed {
                    s.going_home = false;
                    s.closing = false;
                } else if s.closing {
                    if book.read(cx).is_dirty() {
                        s.save(w, cx);
                    } else {
                        s.remember_place(cx);
                        s.save_preferences(cx);
                        if s.going_home {
                            cx.emit(Home(s.prefs.clone()));
                        } else {
                            w.remove_window();
                        }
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
        if self.files.active {
            self.notice = Some("Espera a que se complete la operación antes de cerrar.".into());
            cx.notify();
            return false;
        }
        if !self.book.read(cx).is_dirty() {
            self.remember_place(cx);
            self.save_preferences(cx);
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
        if self.split.as_ref().is_some_and(|p| {
            self.book
                .read(cx)
                .project()
                .node(p.other.read(cx).id)
                .is_none()
        }) {
            self.stop_split(w, cx);
        }
        self.binder.reveal(id, self.book.read(cx));
        self.sync_inspector(w, cx);
        self.editor.update(cx, |e, cx| e.show(id, cx));
        self.plan.refresh(self.book.read(cx), self.panels(w).center);
        self.focus_content(w, cx);
        self.notice = None;
        self.load_task = None;
        self.jump = None;
        if let Some(load) = request {
            let io = self.io.clone();
            self.load_task = Some(cx.spawn_in(w, async move |this, cx| {
                let result = io.run(move |repo| repo.load(id)).await;
                _ = this.update_in(cx, |s, w, cx| {
                    if !s.book.read(cx).is_current(load) {
                        if let Some(split) = &s.split
                            && split.other.read(cx).id == id
                            && let Ok(body) = result
                        {
                            s.book.update(cx, |b, _| b.load_pinned(id, body));
                            split.other.update(cx, |e, cx| e.show(id, cx));
                            cx.notify();
                        }
                        return;
                    }
                    match result {
                        Ok(body) => {
                            s.book.update(cx, |b, _| b.loaded(load, body));
                            s.editor.update(cx, |e, cx| e.show(id, cx));
                            s.reveal_match(w, cx);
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
        self.preference(cx, |p| p.dark = !p.dark);
    }
    fn composition(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.focus_mode = !self.focus_mode;
        self.plan.transition += 1;
        self.focus_content(w, cx);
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
        let disabled = self.editor.read(cx).locked
            || draft.is_none_or(|d| match command {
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
}

impl Render for Studio {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let panels = self.panels(w);
        self.plan.resize(panels.center, self.book.read(cx));
        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .font_family(theme::UI)
            .key_context("Studio")
            .on_mouse_up(
                gpui_kit::MouseButton::Left,
                cx.listener(|s, _, _, cx| s.finish_resize(cx)),
            )
            .on_mouse_up_out(
                gpui_kit::MouseButton::Left,
                cx.listener(|s, _, _, cx| s.finish_resize(cx)),
            )
            .on_action(cx.listener(|s, _: &ReturnHome, w, cx| s.home(w, cx)))
            .on_action(cx.listener(|s, _: &ToggleSplit, w, cx| s.toggle_split(w, cx)))
            .on_action(cx.listener(|s, _: &OtherPane, w, cx| s.switch_pane(w, cx)))
            .on_action(cx.listener(|s, _: &QuickSearch, w, cx| s.find(Scope::Project, w, cx)))
            .on_action(cx.listener(|s, _: &FindText, w, cx| s.find(Scope::Scene, w, cx)))
            .on_action(cx.listener(|s, _: &ReplaceText, w, cx| s.find(Scope::Replace, w, cx)))
            .on_action(
                cx.listener(|s, _: &OpenProject, w, cx| s.file_dialog(Operation::Open, w, cx)),
            )
            .on_action(cx.listener(|s, _: &NewProject, w, cx| s.file_dialog(Operation::New, w, cx)))
            .on_action(
                cx.listener(|s, _: &ImportBook, w, cx| s.file_dialog(Operation::Import, w, cx)),
            )
            .on_action(cx.listener(|s, _: &SaveCopy, w, cx| s.file_dialog(Operation::Copy, w, cx)))
            .on_action(
                cx.listener(|s, _: &Compile, w, cx| s.file_dialog(Operation::Compile, w, cx)),
            )
            .on_action(
                cx.listener(|s, _: &NewScene, w, cx| s.add_here(lunita_domain::Kind::Text, w, cx)),
            )
            .on_action(
                cx.listener(|s, _: &NewFolder, w, cx| {
                    s.add_here(lunita_domain::Kind::Folder, w, cx)
                }),
            )
            .on_action(cx.listener(|s, _: &ToggleBinder, w, cx| s.toggle_panel(Side::Left, w, cx)))
            .on_action(
                cx.listener(|s, _: &ToggleInspector, w, cx| s.toggle_panel(Side::Right, w, cx)),
            )
            .on_action(cx.listener(|s, _: &Write, w, cx| s.mode(Mode::Write, w, cx)))
            .on_action(cx.listener(|s, _: &Cards, w, cx| s.mode(Mode::Cards, w, cx)))
            .on_action(cx.listener(|s, _: &Outline, w, cx| s.mode(Mode::Outline, w, cx)))
            .on_action(cx.listener(|s, _: &ZoomIn, _, cx| s.adjust_size(1, cx)))
            .on_action(cx.listener(|s, _: &ZoomOut, _, cx| s.adjust_size(-1, cx)))
            .on_action(
                cx.listener(|s, _: &ZoomReset, _, cx| s.preference(cx, |p| p.font_size = 19)),
            )
            .on_action(cx.listener(|s, _: &EndFocus, w, cx| {
                if s.panels(w).drawer.is_some() {
                    s.dismiss_drawer(w, cx);
                } else if s.focus_mode {
                    s.composition(w, cx);
                } else {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|s, _: &FocusTree, w, cx| {
                s.priority = Side::Left;
                s.force_panel = true;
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
            .when_some(self.banner(cx), |v, b| v.child(b))
            .when(!self.focus_mode, |v| v.child(self.top(w, panels, cx)))
            .child(self.content(w, panels, cx))
    }
}
