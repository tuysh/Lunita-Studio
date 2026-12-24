mod atlas;
mod binder;
pub(crate) mod recovery;
mod trash;
use trash::Trash;
mod continuous;
use continuous::Continuous;
mod split;
use split::Split;
mod chrome;
mod comments;
mod pace;
mod panels;
mod preferences;
mod proofreading;
use proofreading::Review;
mod plan;
mod selection;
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
use lunita_application::{
    Autosave, Load, Opened, Preferences, SaveState, SharedLibrary, Worker, Workspace,
};
use lunita_domain::Id;
use std::path::PathBuf;

actions!(
    studio,
    [
        Save,
        ShowBackups,
        Quit,
        ReturnHome,
        ShowKeys,
        ShowSettings,
        ShowVersions,
        NewComment,
        ShowComments,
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
        OpenAtlas,
        Progress,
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
        GoToDocument,
        ShowCommands,
        FindText,
        ReplaceText,
        ReviewSpelling,
        PreviousIssue,
        ToggleSplit,
        ToggleContinuous,
        OtherPane
    ]
);

pub(super) fn bind(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-,", ShowSettings, Some("Studio")),
        KeyBinding::new("f1", ShowKeys, Some("Studio || Welcome")),
        KeyBinding::new("ctrl-=", ZoomIn, Some("Studio")),
        KeyBinding::new("ctrl-+", ZoomIn, Some("Studio")),
        KeyBinding::new("ctrl--", ZoomOut, Some("Studio")),
        KeyBinding::new("ctrl-0", ZoomReset, Some("Studio")),
        KeyBinding::new("escape", EndFocus, Some("Studio")),
        KeyBinding::new("ctrl-q", Quit, Some("Studio")),
        KeyBinding::new("ctrl-w", Quit, Some("Studio")),
    ]);
}

pub(crate) mod shortcuts;

pub(super) struct Home(pub Preferences);
impl gpui_kit::EventEmitter<Home> for Studio {}

pub(super) struct Studio {
    writer: SettingsWriter,
    going_home: bool,
    settings_open: bool,
    book: Entity<Workspace>,
    io: Worker,
    library: SharedLibrary,
    path: PathBuf,
    editor: Entity<Editor>,
    split: Option<Split>,
    continuous: Option<Continuous>,
    binder: Binder,
    trash: Trash,
    inspector: Inspector,
    review: Option<Review>,
    plan: Plan,
    clock: Entity<pace::Clock>,
    atlas: Option<Entity<atlas::Atlas>>,
    selection: Option<selection::SelectionStats>,
    priority: Side,
    force_panel: bool,
    resizing: bool,
    prefs: Preferences,
    _subscriptions: Vec<Subscription>,
    _activation: Subscription,
    save_timer: Option<(Autosave, Task<()>)>,
    load_task: Option<Task<()>>,
    deferred: Option<Load>,
    split_on_load: bool,
    jump: Option<finder::Destination>,
    closing: bool,
    focus_mode: bool,
    controls_hidden: bool,
    protection: recovery::Protection,
    design: lunita_application::BookDesign,
    files: Files,
    notice: Option<String>,
    importing_picture: bool,
}

impl Studio {
    pub(super) fn new(
        library: SharedLibrary,
        speller: lunita_application::SharedSpeller,
        session: Opened,
        writer: SettingsWriter,
        mut prefs: Preferences,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        if let Some(summary) = session.import_report {
            files::import_report(summary, window, cx);
        }
        let path = session.path;
        let workspace = Workspace::new(session.project, session.active, session.body)
            .with_snapshot_counts(session.snapshot_counts);
        let (io, work) = Worker::queue(session.repository);
        // Reuse one thread's allocation arena for the project's SQLite
        // buffers. The queue ends when the last handle to the story drops.
        cx.background_executor()
            .scheduler_executor()
            .spawn_dedicated(move |_| work)
            .detach();
        prefs.remember(path.clone());
        window.set_window_title(&format!("{} · Lunita Studio", workspace.project().title()));
        let book = cx.new(|_| workspace);
        let editor = cx.new(|cx| Editor::new(book.clone(), speller, prefs.clone(), cx));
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
        let clock = cx.new(|_| pace::Clock::new(book.clone()));
        let mut view = Self {
            clock,
            going_home: false,
            settings_open: false,
            writer,
            book,
            editor,
            binder,
            trash: Trash::new(cx),
            inspector,
            review: None,
            plan: Plan::new(cx),
            atlas: None,
            selection: None,
            priority: Side::Left,
            force_panel: false,
            resizing: false,
            io,
            library,
            path,
            prefs,
            _subscriptions: hooks,
            _activation: cx.observe_window_activation(window, |s, w, cx| {
                if !w.is_window_active() && matches!(s.book.read(cx).state(), SaveState::Modified) {
                    s.save(w, cx);
                }
            }),
            split: None,
            continuous: None,
            save_timer: None,
            closing: false,
            load_task: None,
            deferred: None,
            split_on_load: false,
            jump: None,
            focus_mode: false,
            controls_hidden: false,
            protection: recovery::Protection::new(cx.background_executor().now()),
            design: session.design,
            files: Files::default(),
            notice: None,
            importing_picture: false,
        };
        if let Some(place) = resume {
            if place.active != view.book.read(cx).selected() {
                view.select(place.active, window, cx);
            }
            view.editor
                .update(cx, |e, cx| e.resume_at(place.selection, cx));
        }
        if view.in_trash(cx) {
            view.focus_content(window, cx);
        }
        view.remember_place(cx);
        view.save_preferences(cx);
        view
    }

    fn word(&mut self, word: &str, remember: bool, w: &mut Window, cx: &mut Context<Self>) {
        if self.in_trash(cx) || self.editor.read(cx).read_only(cx) {
            return;
        }
        match self.book.update(cx, |b, _| {
            if remember {
                b.learn_word(word)
            } else {
                b.ignore_word(word)
            }
        }) {
            Ok(true) => {
                if remember {
                    self.changed(w, cx);
                }
                cx.notify();
            }
            Ok(false) => {}
            Err(e) => {
                self.notice = Some(e.to_string());
                cx.notify();
            }
        }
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
        let now = cx.background_executor().now();
        if let Some((schedule, _)) = &mut self.save_timer {
            schedule.edited(now);
        } else {
            // One timer per dirty interval. Keystrokes only change its due time.
            let schedule = Autosave::new(now);
            let mut delay = schedule.remaining(now);
            let task = cx.spawn_in(w, async move |this, cx| {
                loop {
                    cx.background_executor().timer(delay).await;
                    let Ok(Some(remaining)) = this.update_in(cx, |s, w, cx| {
                        let (schedule, _) = s.save_timer.as_ref()?;
                        let remaining = schedule.remaining(cx.background_executor().now());
                        if remaining.is_zero() {
                            s.save_timer = None;
                            s.save(w, cx);
                            return None;
                        }
                        Some(remaining)
                    }) else {
                        break;
                    };
                    delay = remaining;
                }
            });
            self.save_timer = Some((schedule, task));
        }
        cx.notify();
    }
    fn save(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(batch) = self.book.update(cx, |book, _| book.begin_save()) else {
            return;
        };
        self.save_timer = None;
        let revision = batch.revision;
        let history_changed = !batch.captures.is_empty() || batch.recovered_trash.is_some();
        let io = self.io.clone();
        let book = self.book.clone();
        cx.spawn_in(w, async move |this, cx| {
            let result = io.run(move |repo| repo.save(&batch)).await;
            _ = this.update_in(cx, |s, w, cx| {
                if s.book != book {
                    return;
                }
                let failed = result.is_err();
                if failed {
                    s.controls_hidden = false;
                }
                book.update(cx, |b, _| b.finish_save(revision, result));
                if !failed && history_changed && s.inspector.history && !s.in_trash(cx) {
                    s.read_versions(w, cx);
                }
                if failed {
                    s.backup_save_failed(cx);
                }
                if s.files.active {
                    s.advance_files(failed, w, cx);
                } else if failed {
                    s.going_home = false;
                    s.closing = false;
                } else if s.closing {
                    s.finish_close(w, cx);
                } else if book.read(cx).is_dirty() {
                    s.changed(w, cx);
                } else {
                    s.checkpoint(false, w, cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    fn finish_close(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.should_close(w, cx) {
            if self.going_home {
                cx.emit(Home(self.prefs.clone()));
            } else {
                w.remove_window();
            }
        }
    }
    fn quit(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.should_close(w, cx) {
            w.remove_window();
        }
    }
    pub(super) fn should_close(&mut self, w: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.files.active {
            self.notice = Some("Espera a que se complete la operación antes de cerrar.".into());
            cx.notify();
            return false;
        }
        if !self.book.read(cx).is_dirty() {
            if self.checkpoint(true, w, cx) {
                self.closing = true;
                return false;
            }
            self.remember_place(cx);
            self.save_preferences(cx);
            return true;
        }
        self.closing = true;
        self.save(w, cx);
        false
    }
    fn select(&mut self, id: Id, w: &mut Window, cx: &mut Context<Self>) {
        if self.plan.mode == Mode::Atlas {
            self.plan.mode = Mode::Write;
            self.atlas = None;
            self.plan.transition += 1;
        }
        let Ok(request) = self.book.update(cx, |b, _| b.select(id)) else {
            return;
        };
        self.end_review(cx);
        let trash = self.in_trash(cx);
        if trash {
            self.focus_mode = false;
            self.inspector.suspend();
            self.selection = None;
            self.stop_continuous(cx);
            self.trash
                .remember(self.editor.read(cx).id, self.book.read(cx));
        }
        if trash
            || self.split.as_ref().is_some_and(|p| {
                self.book
                    .read(cx)
                    .project()
                    .node(p.other.read(cx).id)
                    .is_none()
            })
        {
            self.stop_split(w, cx);
        }
        self.notice = None;
        self.load_task = None;
        self.deferred = request;
        self.split_on_load = false;
        self.jump = None;
        self.binder.reveal(id, self.book.read(cx));
        if !trash {
            self.sync_inspector(w, cx);
            self.plan.refresh(self.book.read(cx));
        }
        self.editor.update(cx, |e, cx| e.show(id, cx));
        self.focus_content(w, cx);
        if trash {
            if !trash::list_view(self.book.read(cx))
                || (id == Id::TRASH && self.book.read(cx).has_trash_document())
            {
                self.load_selected(w, cx);
            }
        } else if self.plan.mode == Mode::Write || self.focus_mode || self.inspector.history {
            self.load_selected(w, cx);
        }
        cx.notify();
    }

    // Planning uses the project's metadata. Defer I/O until something actually
    // needs the prose, and keep the workspace ticket for stale result checks.
    fn load_selected(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(load) = self.deferred.take() {
            let id = load.id;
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
                            s.resume_review(w, cx);
                            if std::mem::take(&mut s.split_on_load) {
                                s.toggle_split(w, cx);
                            }
                        }
                        Err(err) => {
                            s.split_on_load = false;
                            s.jump = None;
                            s.deferred = Some(load);
                            s.report_load_error(err.to_string());
                        }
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
        let next = p.text_neighbors(b.selected(), forward).next();
        if let Some(id) = next {
            self.select(id, w, cx);
        }
    }
    fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.preference(cx, |p| p.dark = !p.dark);
    }
    fn composition(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.in_trash(cx) {
            return;
        }
        self.end_review(cx);
        self.focus_mode = !self.focus_mode;
        self.controls_hidden = false;
        self.split_on_load = false;
        if self.focus_mode {
            self.load_selected(w, cx);
        }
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
        let disabled = self.editor.read(cx).read_only(cx)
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
        let panels = self.panels(w, cx);
        self.trash.refresh(self.book.read(cx));
        if !self.in_trash(cx) {
            self.selection_stats(cx);
            self.plan.resize(
                panels.center,
                crate::widgets::content_size(w).height / w.rem_size(),
                w.rem_size(),
                self.book.read(cx),
            );
        }
        // The GPUI root paints the theme background behind Studio and both panes.
        v_flex()
            .size_full()
            .text_color(cx.theme().foreground)
            .font_family(theme::UI)
            .key_context("Studio")
            .when(self.focus_mode && self.controls_hidden, |v| {
                v.on_mouse_move(cx.listener(|s, _, _, cx| {
                    s.controls_hidden = false;
                    cx.notify();
                }))
                .capture_key_down(cx.listener(
                    |s, event: &gpui_kit::KeyDownEvent, _, cx| {
                        if event.keystroke.key == "tab" {
                            s.controls_hidden = false;
                            cx.notify();
                        }
                    },
                ))
            })
            .on_action(cx.listener(|s, _: &ShowSettings, w, cx| s.open_settings(w, cx)))
            .on_action(cx.listener(|s, _: &ShowKeys, w, cx| s.shortcuts(w, cx)))
            .on_action(cx.listener(|s, _: &ShowVersions, w, cx| s.show_versions(w, cx)))
            .on_action(cx.listener(|s, _: &NewComment, w, cx| s.comments(true, w, cx)))
            .on_action(cx.listener(|s, _: &ShowComments, w, cx| s.comments(false, w, cx)))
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
            .on_action(cx.listener(|s, _: &ToggleContinuous, w, cx| s.toggle_continuous(w, cx)))
            .on_action(cx.listener(|s, _: &OtherPane, w, cx| s.switch_pane(w, cx)))
            .on_action(cx.listener(|s, _: &QuickSearch, w, cx| s.find(Scope::Project, w, cx)))
            .on_action(cx.listener(|s, _: &GoToDocument, w, cx| s.palette(true, w, cx)))
            .on_action(cx.listener(|s, _: &ShowCommands, w, cx| s.palette(false, w, cx)))
            .on_action(cx.listener(|s, _: &FindText, w, cx| s.find(Scope::Scene, w, cx)))
            .on_action(cx.listener(|s, _: &ReplaceText, w, cx| s.find(Scope::Replace, w, cx)))
            .on_action(cx.listener(|s, _: &ReviewSpelling, w, cx| s.review_step(true, w, cx)))
            .on_action(cx.listener(|s, _: &PreviousIssue, w, cx| s.review_step(false, w, cx)))
            .on_action(
                cx.listener(|s, _: &OpenProject, w, cx| s.file_dialog(Operation::Open, w, cx)),
            )
            .on_action(cx.listener(|s, _: &NewProject, w, cx| s.file_dialog(Operation::New, w, cx)))
            .on_action(
                cx.listener(|s, _: &ImportBook, w, cx| s.file_dialog(Operation::Import, w, cx)),
            )
            .on_action(cx.listener(|s, _: &ShowBackups, w, cx| s.show_backups(w, cx)))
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
            .on_action(cx.listener(|s, _: &Write, w, cx| s.open_view(Mode::Write, w, cx)))
            .on_action(cx.listener(|s, _: &Cards, w, cx| s.open_view(Mode::Cards, w, cx)))
            .on_action(cx.listener(|s, _: &Outline, w, cx| s.open_view(Mode::Outline, w, cx)))
            .on_action(cx.listener(|s, _: &Progress, w, cx| s.progress(w, cx)))
            .on_action(cx.listener(|s, _: &OpenAtlas, w, cx| s.open_view(Mode::Atlas, w, cx)))
            .on_action(cx.listener(|s, _: &ZoomIn, _, cx| s.adjust_size(1, cx)))
            .on_action(cx.listener(|s, _: &ZoomOut, _, cx| s.adjust_size(-1, cx)))
            .on_action(cx.listener(|s, _: &ZoomReset, _, cx| {
                s.preference(cx, |p| p.font_size = Preferences::default().font_size)
            }))
            .on_action(cx.listener(|s, _: &EndFocus, w, cx| {
                if s.review.is_some() {
                    s.close_review(w, cx);
                } else if s.panels(w, cx).drawer.is_some() {
                    s.dismiss_drawer(w, cx);
                } else if s.focus_mode {
                    s.composition(w, cx);
                } else if s.in_trash(cx) {
                    s.trash_back(w, cx);
                } else if s.plan.mode == Mode::Atlas {
                    s.mode(Mode::Write, w, cx);
                } else if !s
                    .editor
                    .update(cx, |editor, cx| editor.dismiss_tools(w, cx))
                {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|s, _: &FocusTree, w, cx| {
                s.end_review(cx);
                if s.plan.mode == Mode::Atlas {
                    s.mode(Mode::Write, w, cx);
                }
                s.priority = Side::Left;
                s.force_panel = true;
                s.prefs.binder = true;
                s.focus_mode = false;
                s.binder.focus.focus(w, cx);
                cx.notify();
            }))
            .on_action(cx.listener(|s, _: &Save, w, cx| s.save(w, cx)))
            .on_action(cx.listener(|s, _: &Quit, w, cx| s.quit(w, cx)))
            .on_action(cx.listener(|s, _: &NextScene, w, cx| s.adjacent(true, w, cx)))
            .on_action(cx.listener(|s, _: &PreviousScene, w, cx| s.adjacent(false, w, cx)))
            .on_action(cx.listener(|s, _: &ToggleTheme, _, cx| s.toggle_theme(cx)))
            .on_action(cx.listener(|s, _: &FocusMode, w, cx| s.composition(w, cx)))
            .child(self.top(w, panels, cx))
            .when_some(self.banner(w, cx), |v, b| v.child(b))
            .child(self.content(w, panels, cx))
    }
}
