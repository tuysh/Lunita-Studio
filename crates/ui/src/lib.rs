//! Native input adapter. I/O crosses the application's two outbound ports.
mod dates;
mod editor;
mod home;
mod new_story;
mod settings;
mod studio;
pub mod theme;
mod widgets;

use gpui_kit::{
    App, Entity, FocusHandle, ImageSource, ImgResourceLoader, Subscription, Window,
    component::{ActiveTheme, v_flex},
    img,
    prelude::*,
};
use lunita_application::{Preferences, SharedLibrary, SharedSpeller};
use settings::SettingsWriter;
use std::{path::PathBuf, sync::Arc};
use studio::{
    Studio,
    files::{self, Operation, Request},
};

enum Launch {
    Initial(Option<PathBuf>),
    Recent(PathBuf),
    Example,
    Explicit(Request),
}

pub struct Desktop {
    library: SharedLibrary,
    speller: SharedSpeller,
    studio: Option<Entity<Studio>>,
    form: Option<Entity<new_story::NewStory>>,
    prefs: Preferences,
    focus: FocusHandle,
    writer: SettingsWriter,
    return_home: Option<Subscription>,
    error: Option<String>,
    loading: bool,
    ready: bool,
    visits: usize,
    modified: std::collections::BTreeMap<PathBuf, jiff::Timestamp>,
    illustration: Option<&'static str>,
}

impl Desktop {
    pub fn open(
        library: SharedLibrary,
        speller: SharedSpeller,
        path: Option<PathBuf>,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<Self> {
        window.set_window_title("Lunita Studio");
        cx.activate(true);
        studio::bind(cx);
        home::bind(cx);
        let writer = SettingsWriter::new(Arc::clone(&library), cx);
        let root = cx.new(|cx| {
            let mut desktop = Self {
                library,
                speller,
                writer,
                prefs: Preferences::default(),
                focus: cx.focus_handle().tab_stop(true),
                studio: None,
                form: None,
                error: None,
                return_home: None,
                loading: false,
                ready: false,
                visits: 0,
                modified: Default::default(),
                illustration: None,
            };
            desktop.launch(Launch::Initial(path), window, cx);
            desktop
        });
        let handle = root.downgrade();
        window.on_window_should_close(cx, move |window, cx| {
            let Some(root) = handle.upgrade() else {
                return true;
            };
            let view = root.read(cx).studio.clone();
            if let Some(view) = view {
                view.update(cx, |this, cx| this.should_close(window, cx))
            } else {
                !root.read(cx).loading
            }
        });
        root
    }

    fn cancel_form(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.loading || self.form.is_none() {
            return;
        }
        self.form = None;
        self.home(w, cx);
    }

    fn choose(&mut self, op: Operation, w: &mut Window, cx: &mut Context<Self>) {
        if self.loading {
            return;
        }
        let owner = cx.weak_entity();
        if self.form.is_some() {
            return;
        }
        if op == Operation::New {
            let cancel = cx.weak_entity();
            let dir = self.library.default_dir();
            self.error = None;
            self.visits += 1;
            self.form = Some(cx.new(|cx| {
                new_story::NewStory::new(
                    dir,
                    true,
                    Box::new(move |req, w, cx| {
                        owner
                            .update(cx, |s, cx| s.launch(Launch::Explicit(req), w, cx))
                            .map_err(|_| lunita_application::Failure::Disconnected)
                    }),
                    Box::new(move |w, cx| {
                        _ = cancel.update(cx, |s, cx| s.cancel_form(w, cx));
                    }),
                    w,
                    cx,
                )
            }));
            cx.notify();
            return;
        }
        files::dialog(
            op,
            self.library.default_dir(),
            String::new(),
            w,
            cx,
            move |req, w, cx| {
                _ = owner.update(cx, |desktop, cx| {
                    desktop.launch(Launch::Explicit(req), w, cx)
                });
                Ok(())
            },
        );
    }

    fn home(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.studio = None;
        self.return_home = None;
        self.visits += 1;
        self.refresh_dates(cx);
        self.focus.focus(w, cx);
        w.set_window_title("Inicio · Lunita Studio");
        cx.notify();
    }

    fn release_art(&mut self, w: &mut Window, cx: &mut App) {
        if let Some(name) = self.illustration.take() {
            let art = ImageSource::from(name);
            if let ImageSource::Resource(resource) = &art
                && let Some(Ok(decoded)) = cx.fetch_asset::<ImgResourceLoader>(resource)
            {
                cx.drop_image(decoded, Some(w));
            }
            art.remove_asset(cx);
        }
    }

    fn launch(&mut self, launch: Launch, window: &mut Window, cx: &mut Context<Self>) {
        if self.loading {
            return;
        }
        self.loading = true;
        self.error = None;
        let library = Arc::clone(&self.library);
        let start = cx.background_spawn(async move {
            let prefs = matches!(launch, Launch::Initial(_))
                .then(|| library.preferences().unwrap_or_default());
            let session = match launch {
                Launch::Initial(None) => Ok(None),
                Launch::Initial(Some(path)) | Launch::Recent(path) => library.open(&path).map(Some),
                Launch::Example => library.example().map(Some),
                Launch::Explicit(request) => request.open_session(library).map(Some),
            };
            (prefs, session)
        });
        cx.spawn_in(window, async move |this, cx| {
            let (prefs, session) = start.await;
            _ = this.update_in(cx, |this, w, cx| {
                this.ready = true;
                this.loading = false;
                if let Some(prefs) = prefs {
                    this.prefs = prefs;
                    studio::shortcuts::install(&mut this.prefs, cx);
                    theme::apply(&this.prefs, cx);
                }
                match session {
                    Ok(Some(session)) => {
                        this.form = None;
                        this.release_art(w, cx);
                        let library = Arc::clone(&this.library);
                        let view = cx.new(|cx| {
                            Studio::new(
                                library,
                                Arc::clone(&this.speller),
                                session,
                                this.writer.clone(),
                                this.prefs.clone(),
                                w,
                                cx,
                            )
                        });
                        this.return_home = Some(cx.subscribe_in(
                            &view,
                            w,
                            |this, _, event: &studio::Home, w, cx| {
                                this.prefs = event.0.clone();
                                this.home(w, cx);
                            },
                        ));
                        this.studio = Some(view);
                    }
                    Ok(None) => this.home(w, cx),
                    Err(e) if this.form.is_some() => {
                        if let Some(form) = &this.form {
                            form.update(cx, |s, cx| s.failed(e.to_string(), cx));
                        }
                    }
                    Err(e) => {
                        this.error = Some(e.to_string());
                        this.home(w, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

impl Render for Desktop {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(studio) = &self.studio {
            return studio.clone().into_any_element();
        }
        if self.ready {
            return self.welcome(w, cx);
        }
        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .gap_4()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(img("lunita.svg").size_12())
            .child(gpui_kit::div().text_xl().child("Lunita Studio"))
            .into_any_element()
    }
}
