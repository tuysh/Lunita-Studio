//! Process lifecycle and composition root.
use gpui_kit::{Bounds, WindowBounds, WindowOptions, px, size};
use lunita_storage::LocalLibrary;
use lunita_ui::{Desktop, theme};
use std::{path::PathBuf, sync::Arc};

#[cfg(target_os = "linux")]
mod graphics;

fn main() {
    let mut args = std::env::args_os().skip(1).peekable();
    #[cfg(target_os = "linux")]
    let opengl = args.next_if(|arg| arg == "--opengl").is_some();
    if args.next_if(|arg| arg == "--thumbnail").is_some() {
        let (Some(source), Some(output), Some(size), None) =
            (args.next(), args.next(), args.next(), args.next())
        else {
            eprintln!("Uso: lunita-studio --thumbnail proyecto.lun salida.png tamaño");
            std::process::exit(2);
        };
        let Ok(size) = size.to_string_lossy().parse() else {
            std::process::exit(2)
        };
        if let Err(e) = lunita_storage::thumbnail(source.as_ref(), output.as_ref(), size) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    let path = args.next().map(PathBuf::from);
    if args.next().is_some() {
        eprintln!("Abre un proyecto por ventana. Uso: lunita-studio [--opengl] [proyecto.lun]");
        std::process::exit(2);
    }
    if path
        .as_deref()
        .is_some_and(|p| p.as_os_str() == "--version" || p.as_os_str() == "-V")
    {
        println!("Lunita Studio {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if path
        .as_deref()
        .is_some_and(|p| p.as_os_str() == "--help" || p.as_os_str() == "-h")
    {
        println!(
            "Lunita Studio {}\nUso: lunita-studio [--opengl] [proyecto.lun]\n     lunita-studio --thumbnail proyecto.lun salida.png tamaño\nSin argumentos se muestra Inicio.\n      --opengl     Usa OpenGL si falla el controlador Vulkan en Linux\n  -V, --version    Muestra la versión\n  -h, --help       Muestra esta ayuda",
            env!("CARGO_PKG_VERSION")
        );
        return;
    }
    #[cfg(target_os = "linux")]
    if opengl {
        graphics::use_opengl(path.as_deref());
    }
    let library = Arc::new(LocalLibrary::discover());
    gpui_kit::application()
        .with_assets(theme::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            gpui_kit::component::set_locale("es");
            theme::load_fonts(cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let options = WindowOptions {
                app_id: Some("me.lunita.Studio".into()),
                window_min_size: Some(size(px(700.), px(460.))),
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(1360.), px(850.)),
                    cx,
                ))),
                window_decorations: Some(gpui_kit::WindowDecorations::Client),
                ..gpui_kit::component::TitleBar::window_options()
            };
            let window = gpui_kit::open_window(options, cx, move |w, cx| {
                #[cfg(target_os = "linux")]
                graphics::check_adapter(w, path.as_deref());
                Desktop::open(library, lunita_proofreading::Spanish::shared(), path, w, cx)
            });
            cx.spawn(async move |_| {
                if let Err(error) = window.await {
                    eprintln!("Lunita no pudo abrir la ventana. Revisa la sesión de escritorio o prueba con --opengl.\n{error:#}");
                    std::process::exit(1);
                }
            })
            .detach();
        });
}
