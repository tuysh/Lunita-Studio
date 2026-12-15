//! Process lifecycle and composition root.
use gpui_kit::{Bounds, WindowBounds, WindowOptions, prelude::*, px, size};
use lunita_storage::LocalLibrary;
use lunita_ui::{Desktop, theme};
use std::{path::PathBuf, sync::Arc};

fn main() {
    let mut args = std::env::args_os().skip(1);
    let path = args.next().map(PathBuf::from);
    if path
        .as_deref()
        .is_some_and(|p| p.as_os_str() == "--help" || p.as_os_str() == "-h")
    {
        println!(
            "Lunita Studio {}\nUso: lunita-studio [proyecto.lun]",
            env!("CARGO_PKG_VERSION")
        );
        return;
    }
    let library = Arc::new(LocalLibrary::discover());
    gpui_kit::application()
        .with_assets(theme::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            theme::load_fonts(cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let options = WindowOptions {
                app_id: Some("io.github.tuysh.LunitaStudio".into()),
                window_min_size: Some(size(px(700.), px(460.))),
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(1360.), px(850.)),
                    cx,
                ))),
                ..Default::default()
            };
            gpui_kit::open_window(options, cx, move |w, cx| {
                Desktop::open(library, path, w, cx)
            })
            .detach_and_log_err(cx);
        });
}
