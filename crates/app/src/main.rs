//! The composition root owns the process lifecycle and selects adapters.
use gpui_kit::{Bounds, WindowBounds, WindowOptions, prelude::*, px, size};
use lunita_ui::Studio;

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(|cx| {
            gpui_kit::init(cx);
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
            gpui_kit::open_window(options, cx, Studio::open).detach_and_log_err(cx);
        });
}
