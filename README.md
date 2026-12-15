# Lunita Studio

Un editor de escritorio en español para planear, escribir y revisar historias en Linux. Cada proyecto es un archivo local `.lun`. Puedes trabajar sin conexión.

[Descargas para Linux](https://github.com/tuysh/Lunita-Studio/releases) · [Instalación](packaging/linux/LEEME.md) · [Rendimiento](docs/mediciones.md)

![La última marea abierta en el editor de Lunita Studio](docs/img/escritura.png)

## Primeros pasos

Elige **Nueva historia** y escribe un título. Decide dónde guardar el archivo y si prefieres empezar en blanco, con una novela o con un relato de tres escenas. Puedes cambiar toda la estructura después.

**Abrir historia** recupera un proyecto de Lunita. Desde **Recientes** puedes volver al punto donde dejaste el cursor. Si quieres probar la aplicación primero, abre *La última marea*. Es una historia de ejemplo que puedes editar. La [guía de la primera sesión](docs/guia.md) explica cómo reordenar escenas, consultar referencias y probar otro final.

![Pantalla de inicio de Lunita con el atajo a la historia de ejemplo](docs/img/inicio.png)

## Del esquema a la última revisión

- **Organiza** las escenas en el árbol del proyecto. Las carpetas también admiten texto. Arrastra un capítulo o usa el teclado para cambiar su posición. Guarda el material de referencia en Investigación.
- **Planifica** en Fichas y Esquema. Las dos vistas comparten la selección y el orden con el editor. En el Inspector puedes anotar la sinopsis, el estado, la etiqueta y la meta de cada escena.
- **Escribe** con una escena a la vista, recorre varias en un texto continuo o abre un segundo panel para consultar otra parte del proyecto. Al seleccionar un fragmento, el pie del editor muestra el recuento de la selección. El modo de concentración oculta los controles y devuelve el espacio al texto.
- **Revisa** con el buscador o captura una instantánea antes de cambiar una escena. Al restaurar una versión anterior, Lunita conserva la versión que reemplazas.

| Fichas | Dos escenas en modo oscuro |
| --- | --- |
| [![Fichas con título, sinopsis y estado](docs/img/fichas.png)](docs/img/fichas.png) | [![Editor dividido con dos escenas](docs/img/division.png)](docs/img/division.png) |

| Quiero… | Atajo predeterminado |
| --- | --- |
| Abrir el ejemplo desde Inicio | Ctrl+E |
| Crear una escena o una carpeta | Ctrl+N o Ctrl+Alt+N |
| Cambiar entre Escribir, Fichas y Esquema | Ctrl+1, Ctrl+2 o Ctrl+3 |
| Abrir el buscador de proyecto | Ctrl+K |
| Buscar o reemplazar en la escena | Ctrl+F o Ctrl+H |
| Activar la escritura continua | F5 |
| Dividir el editor o cambiar de panel | Ctrl+Alt+D o F8 |
| Ver el Inspector o las instantáneas | F7 o F9 |
| Entrar en concentración | F11 |
| Volver a Inicio | Ctrl+Mayús+W |
| Consultar y personalizar los atajos | F1 |

## Archivos y compatibilidad

Esta es una versión inicial. Conserva una copia independiente de tus manuscritos. El guardado automático se activa al hacer una pausa de medio segundo, al cambiar de ventana o cada diez segundos si sigues escribiendo. **Guardar una copia** permite elegir otro archivo sin interrumpir la edición del original.

**Importar manuscrito** crea un proyecto independiente a partir de TXT, RTF, OpenWriting o un proyecto descomprimido de Scrivener. La conversión desde Scrivener es parcial y experimental. Se ha probado con datos sintéticos. Lee los [formatos admitidos y los límites de conversión](docs/formato-lun.md) antes de importar. Los archivos adjuntos se quedan en el original.

La compilación básica reúne las escenas marcadas en texto, Markdown o HTML. La maquetación de portadas y páginas y la personalización del PDF quedan para la última etapa del proyecto.

## Consumo de recursos

En la [prueba de la versión 1.0.0](docs/mediciones.md#lunita-studio-100) con renderizado por software, Lunita usó 180 MiB de RAM en Inicio y 179 MiB con 1.000 escenas. Con ese proyecto en reposo consumió el 0,33 % de un núcleo. Al pegar dos millones de palabras en párrafos cortos, la mediana hasta ver el texto fue de 108 ms y la del pico de memoria fue de 211 MiB. Las cifras cambian según el equipo y el controlador gráfico.

## Compilar y ejecutar en Linux

Se usa Rust estable con edición 2024. El mínimo declarado es 1.95 y se ha probado con 1.100.1. Hace falta una sesión gráfica X11 o Wayland, un controlador Vulkan u OpenGL compatible y las bibliotecas de desarrollo de la plataforma. En Debian o Ubuntu, una base para compilar es la siguiente.

```sh
sudo apt install build-essential pkg-config cmake clang libfontconfig1-dev \
  libx11-dev libxcb1-dev libxcb-xkb-dev libwayland-dev libxkbcommon-dev \
  libxkbcommon-x11-dev libasound2-dev libvulkan-dev
cargo run --locked --release
```

Si falla el controlador Vulkan, usa **Abrir con OpenGL** en el menú contextual del lanzador o añade `--opengl` antes de la ruta del proyecto. Para abrir una historia directamente, ejecuta `cargo run --locked --release -- "Mi historia.lun"`. El selector de archivos utiliza el portal del escritorio. También se pueden pegar rutas completas.

### Paquetes

```sh
python3 scripts/package_linux.py
python3 scripts/package_linux.py --release --tag v1.0.0
python3 scripts/verify_linux.py --tag v1.0.0 --smoke
```

El primer comando crea un archivo `.tar.gz` para la arquitectura del equipo. El segundo crea AppImage, RPM y DEB para Linux x86-64 en `dist/` con sus sumas SHA-256. El tercero verifica los paquetes y los ejecuta en pantallas virtuales. En Ubuntu se necesitan `curl`, `dpkg-dev`, `rpm`, `cpio`, `desktop-file-utils`, `shared-mime-info` y las [dependencias de las pruebas gráficas](docs/mediciones.md). La [guía de publicación](docs/publicacion.md) explica el ensayo en GitHub Actions y la publicación automática al subir una etiqueta.

## Desarrollo

La [arquitectura hexagonal](docs/arquitectura.md) mantiene la edición y los casos de uso independientes de GPUI y SQLite. El ejecutable conecta los adaptadores.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --features driver --locked -- -D warnings
cargo test --workspace --locked
```

Las [mediciones en Linux](docs/mediciones.md) incluyen memoria, CPU en reposo, escritura, navegación y pegados grandes. Se publican los datos sintéticos y las instrucciones para repetir las pruebas bajo Xvfb con renderizado por software.

Las fuentes, los iconos y la ilustración de Inicio se describen en los [créditos visuales](crates/ui/assets/README.md).
