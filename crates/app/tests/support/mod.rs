//! Native keyboard navigation, editing and saving through the real file adapter.
use gpui_kit::{
    App, AppContext, Context, TestAppContext, Window, WindowHandle, base::Root, px, size,
    test::TestWindowExt,
};
use lunita_application::{Library, Preferences};
use lunita_storage::LocalLibrary;
use lunita_ui::Desktop;
use std::{sync::Arc, time::Duration};

pub struct Manuscript {
    window: WindowHandle<Root>,
    pub library: Arc<LocalLibrary>,
    _files: tempfile::TempDir,
}

impl Manuscript {
    pub fn open(cx: &mut TestAppContext, text: &str, scale: f32) -> Self {
        Self::with_setup(cx, text, scale, |library, _| {
            library.example().unwrap().path
        })
    }

    pub fn with_setup(
        cx: &mut TestAppContext,
        text: &str,
        scale: f32,
        setup: impl FnOnce(&LocalLibrary, &mut Preferences) -> std::path::PathBuf,
    ) -> Self {
        let files = tempfile::tempdir().unwrap();
        let library = Arc::new(LocalLibrary::new(
            files.path().join("config"),
            files.path().join("data"),
            files.path().into(),
        ));
        let mut prefs = Preferences::default();
        prefs.reduced_motion = true;
        prefs.scale = scale;
        let path = setup(&library, &mut prefs);
        library.save_preferences(&prefs).unwrap();
        cx.update(gpui_kit::init);
        let local = Arc::clone(&library);
        let dims = if scale > 1. {
            size(px(700.), px(460.))
        } else {
            size(px(1260.), px(800.))
        };
        let window = cx.open_window(dims, |w, cx: &mut Context<Root>| {
            let desktop = Desktop::open(
                local,
                lunita_proofreading::Spanish::shared(),
                Some(path),
                w,
                cx,
            );
            Root::new(desktop, w, cx)
        });
        let this = Self {
            window,
            library,
            _files: files,
        };
        this.act(cx, |w, cx| {
            w.press("ctrl-a", cx);
            cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text.into()));
            w.press("ctrl-v", cx);
        });
        this
    }

    pub fn act(&self, cx: &mut TestAppContext, f: impl FnOnce(&mut Window, &mut App)) {
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(300));
        cx.run_until_parked();
        cx.update_window(self.window.into(), |_, w, cx| {
            w.simulate_next_frame(cx);
            w.render_frame(cx);
            f(w, cx);
        })
        .unwrap();
    }

    pub fn check_saved(&self, cx: &mut TestAppContext, expected: &str) {
        self.act(cx, |w, cx| w.press("ctrl-shift-w", cx));
        cx.run_until_parked();
        assert_eq!(self.library.example().unwrap().body.text(), expected);
    }
}
