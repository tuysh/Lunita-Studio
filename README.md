# Lunita Studio

Editor de escritorio para escribir y organizar textos largos en Linux. La interfaz
está en español y se construye en Rust con GPUI. Proyecto en desarrollo.

## Compilar

Se necesita Rust estable, las bibliotecas de desarrollo para X11, Wayland,
xkbcommon, ALSA y Vulkan, y un controlador Vulkan para ejecutar la interfaz.

```sh
cargo run --locked --release
cargo test --locked --workspace
```

## Arquitectura hexagonal

| Crate | Responsabilidad |
| --- | --- |
| `lunita-domain` | Reglas de edición, formato y estructura del manuscrito |
| `lunita-application` | Casos de uso y puertos |
| `lunita-storage` | Adaptadores de salida para proyectos locales |
| `lunita-ui` | Adaptador de entrada de escritorio |
| `lunita-studio` | Arranque, composición y ciclo de vida de la ventana |

El dominio se puede probar por separado con `cargo test -p lunita-domain`.
La interfaz y el almacenamiento se conectan en el ejecutable.
