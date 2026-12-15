//! Native input adapter. I/O crosses the application's two outbound ports.
mod editor;
mod studio;
pub mod theme;
mod widgets;

use gpui_kit::{
    App, Entity, Window,
    component::{ActiveTheme, button::Button, v_flex},
    img,
    prelude::*,
};
use lunita_application::SharedLibrary;
use std::path::PathBuf;
use studio::Studio;

pub struct Desktop {
    library: SharedLibrary,
    studio: Option<Entity<Studio>>,
    error: Option<String>,
}

impl Desktop {
    pub fn open(
        library: SharedLibrary,
        path: Option<PathBuf>,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<Self> {
        window.set_window_title("Lunita Studio");
        cx.activate(true);
        studio::bind(cx);
        let root = cx.new(|cx| {
            let mut desktop = Self {
                library,
                studio: None,
                error: None,
            };
            desktop.launch(path, false, window, cx);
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
                true
            }
        });
        root
    }

    fn launch(
        &mut self,
        path: Option<PathBuf>,
        example: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.error = None;
        let library = std::sync::Arc::clone(&self.library);
        let start = cx.background_spawn(async move {
            let prefs = library.preferences().unwrap_or_default();
            let source = path.or_else(|| prefs.recent.first().cloned());
            let project = match source {
                Some(path) if !example => library.open(&path),
                _ => library.example(),
            };
            (prefs, project.and_then(studio::Session::from_file))
        });
        cx.spawn_in(window, async move |this, cx| {
            let (prefs, session) = start.await;
            _ = this.update_in(cx, |this, w, cx| {
                theme::apply(&prefs, cx);
                match session {
                    Ok(session) => {
                        let library = std::sync::Arc::clone(&this.library);
                        this.studio =
                            Some(cx.new(|cx| Studio::new(library, session, prefs, w, cx)));
                    }
                    Err(e) => this.error = Some(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

impl Render for Desktop {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(studio) = &self.studio {
            return studio.clone().into_any_element();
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
            .when_some(self.error.clone(), |view, msg| {
                view.child(gpui_kit::div().max_w_96().text_sm().child(msg))
                    .child(
                        Button::new("open-example")
                            .label("Abrir proyecto de ejemplo")
                            .on_click(cx.listener(|this, _, w, cx| this.launch(None, true, w, cx))),
                    )
            })
            .into_any_element()
    }
}
