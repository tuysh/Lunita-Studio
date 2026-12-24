# Lunita Studio

Un editor de escritorio en español para planear, escribir y revisar historias en Linux. Cada proyecto es un archivo local `.lun`. Puedes trabajar sin conexión.

[Descargas para Linux](https://github.com/tuysh/Lunita-Studio/releases/latest) · [Instalar la versión estable](https://github.com/tuysh/Lunita-Studio/blob/v1.7.0/packaging/linux/LEEME.md) · [Rendimiento](docs/mediciones.md)

**[Lunita Studio 1.7.0](https://github.com/tuysh/Lunita-Studio/releases/tag/v1.7.0)** permite insertar ilustraciones en el manuscrito, cambiar su tamaño sin deformarlas y alinearlas a la izquierda, al centro o a la derecha.

Lunita está disponible en **Flatpak y AppImage**. Las dos ediciones comparten las preferencias, los proyectos recientes y las copias de seguridad. Consulta la [guía de instalación y permisos](packaging/linux/LEEME.md) si vienes de DEB o RPM o si guardas tus historias fuera de Documentos.

Revisa en español sin conexión, comenta pasajes, vincula personajes con escenas y comparte el libro en PDF, Word o EPUB. Si vienes de Scrivener, consulta la [guía para traer tu historia](docs/guia.md#si-vienes-de-scrivener).

![La última marea abierta en el editor de Lunita Studio](docs/img/escritura.png)

## Primeros pasos

Elige **Nueva historia** y escribe un título. Decide dónde guardar el archivo y si prefieres empezar en blanco, con una novela o con un relato de tres escenas. Puedes cambiar toda la estructura después.

**Abrir historia** recupera un proyecto de Lunita. [**Recientes**](docs/img/recientes.png) muestra la última modificación de hasta ocho historias y permite retomar cada una donde dejaste el cursor. Si quieres probar la aplicación primero, abre *La última marea* con Ctrl+E. Es una historia de ejemplo que puedes editar. La [guía de la primera sesión](docs/guia.md) explica cómo reordenar escenas, consultar referencias y probar otro final.

![Pantalla de inicio de Lunita con el atajo a la historia de ejemplo](docs/img/inicio.png)

## La página de escritura

La barra vertical reúne las cuatro vistas del libro. Para ocultarla, abre [**Ajustes**](docs/guia.md#personaliza-lunita) con el engranaje y desactiva **Barra de vistas** en **Apariencia**. El menú de arriba conserva el nombre de la vista actual y sus atajos. Puedes plegar el índice con **Ctrl+Mayús+B** y consultar las notas y la sinopsis con **F7**.

Selecciona una frase para darle formato o comentarla. Pulsa **Esc** para ocultar la barra flotante sin perder la selección. En [**Aa**](docs/img/formato.png) puedes cambiar la letra y el espaciado, resaltar un fragmento o abrir la ortografía.

| Una frase seleccionada | Escritura en modo oscuro |
| --- | --- |
| [![Selección en El faro dormido](docs/img/seleccion.png)](docs/img/seleccion.png) | [![El editor con fondo grafito](docs/img/noche.png)](docs/img/noche.png) |

Para [insertar una ilustración](docs/guia.md#inserta-una-imagen-en-el-manuscrito), arrastra un PNG o JPEG al texto o usa **Aa → Insertar imagen**. Lunita quita los metadatos y guarda la imagen dentro del archivo `.lun` sin reducir su resolución. Haz clic en la imagen para ajustar su ancho y alineación.

## Del esquema a la última revisión

- **Organiza** escenas, carpetas y referencias en el índice del proyecto. Pliega las partes terminadas para tener a mano las escenas en las que trabajas.
- **Planifica** con las fichas agrupadas por parte. En [Esquema](docs/img/esquema.png) puedes plegar una carpeta sin perder su recuento de palabras. La indicación **Parcial** distingue las metas que solo cubren parte del texto. Las escenas conservan el mismo orden en las tres vistas.
- **Conecta** personajes, lugares y tramas en el [Atlas de la historia](docs/guia.md#relaciona-personajes-lugares-y-tramas). Consulta sus apariciones y las escenas en común. En el mapa puedes ver y editar las relaciones sin cargar la prosa.
- **Escribe** en una escena, recorre el libro en continuo o abre dos paneles desde el [menú de la vista actual](docs/img/vista.png). El pie identifica el panel activo y cuenta las palabras de la escena o de la selección. En **Concentración** los controles desaparecen al escribir y vuelven al mover el puntero.
- **Sigue tu avance** con una [meta diaria y sesiones cronometradas](docs/guia.md#consulta-tu-avance-y-escribe-con-temporizador). El gráfico distingue días de crecimiento y días de recorte. El reloj se puede pausar sin interrumpir el editor.
- **Comenta** un pasaje sin cambiar la prosa. Puedes [saltar de una nota a su fragmento](docs/guia.md#comenta-un-fragmento), resolverla e incluso volver a vincularla si quitas la frase original.
- **Corrige** nombres o frases con [Buscar y reemplazar](docs/guia.md#buscar-y-reemplazar). Puedes avanzar aparición por aparición o cambiarlas todas en la escena y deshacer el lote en un paso. Los filtros distinguen mayúsculas, palabras completas y expresiones regulares.
- **Recupera** escenas y carpetas desde la [Papelera](docs/guia.md#recupera-una-escena). Puedes leer y copiar el texto antes de restaurarlo. La papelera se vacía únicamente cuando lo confirmas.
- **Revisa** la sinopsis y las notas en el [Inspector](docs/img/inspector.png). El reloj muestra cuántas [instantáneas](docs/img/historial.png) tiene cada escena. Al [comparar dos versiones](docs/img/comparar.png) puedes saltar entre las frases añadidas y retiradas y ver cuánto varió el recuento de palabras. Al restaurar, Lunita conserva el texto que reemplazas.

| Fichas | Dos escenas en modo oscuro |
| --- | --- |
| [![Fichas con título, sinopsis y estado](docs/img/fichas.png)](docs/img/fichas.png) | [![Editor dividido con dos escenas](docs/img/division.png)](docs/img/division.png) |

| Perfiles del Atlas | Mapa de escenas |
| --- | --- |
| [![Perfil de Vera con sus apariciones](docs/img/atlas.png)](docs/img/atlas.png) | [![Personajes de La última marea por escena](docs/img/mapa-escenas.png)](docs/img/mapa-escenas.png) |

| Quiero… | Atajo predeterminado |
| --- | --- |
| Abrir el ejemplo desde Inicio | Ctrl+E |
| Crear una escena o una carpeta | Ctrl+N o Ctrl+Alt+N |
| Cambiar entre Escribir, Fichas y Esquema | Ctrl+1, Ctrl+2 o Ctrl+3 |
| Abrir el Atlas y su mapa de escenas | Ctrl+4 |
| Consultar el progreso o iniciar una sesión | Ctrl+5 |
| Enviar la selección del índice a Papelera | Supr |
| Volver de una vista previa a Papelera | Esc |
| Ver y recuperar copias de seguridad | Ctrl+Alt+B |
| [Buscar una acción o abrir un documento](docs/guia.md#encuentra-acciones-y-documentos) | Ctrl+Mayús+P o Ctrl+P |
| Abrir el buscador de proyecto | Ctrl+K |
| Comentar el texto seleccionado | Ctrl+Alt+M |
| Consultar comentarios del proyecto | Ctrl+Mayús+M |
| Revisar la ortografía o ir al aviso siguiente | F3 |
| Volver al aviso anterior | Mayús+F3 |
| Ver sugerencias en el cursor | Mayús+F10 |
| Buscar o reemplazar en la escena | Ctrl+F o Ctrl+H |
| Importar o exportar un manuscrito | Ctrl+Mayús+O o Ctrl+Mayús+E |
| Activar la escritura continua | F5 |
| Dividir el editor o cambiar de panel | Ctrl+Mayús+D o F8 |
| Ver el Inspector o las instantáneas | F7 o F9 |
| Activar o desactivar concentración | F11 (Esc también permite salir) |
| Cambiar el tema claro u oscuro | Ctrl+Mayús+L |
| Volver a Inicio | Ctrl+Mayús+W |
| Salir de Lunita | Ctrl+Q |
| Consultar y personalizar los atajos | F1 |

## Revisión en español sin conexión

Pulsa **F3** para revisar una escena o el manuscrito entero. El panel muestra cada palabra en su frase y permite corregirla, omitirla o añadirla al diccionario de la historia. También distingue repeticiones contiguas y te deja conservarlas cuando son intencionadas.

**Autocorregir al escribir** es opcional. Al pulsar espacio o Intro, Lunita corrige erratas frecuentes. Puedes deshacer el cambio con Ctrl+Z. El texto pegado se mantiene intacto. Consulta la [guía de uso](docs/guia.md#ortografía-y-autocorrección) y los [créditos de Spellbook y RLA-ES](crates/proofreading/assets/ORIGEN.md).

![El panel de Ortografía propone «pájaro» y muestra la frase donde aparece](docs/img/ortografia.png)

## Archivos y compatibilidad

Lunita 1.7.0 abre directamente los archivos `.lun` de las versiones 1.0.0, 1.1.0, 1.1.1, 1.2.0, 1.2.1, 1.3.0, 1.3.1, 1.3.2, 1.4.0, 1.5.0, 1.6.0 y 1.6.1. Si necesitas abrir el manuscrito en una versión anterior, guarda una copia antes de insertar la primera imagen. Los proyectos guardados con imágenes requieren Lunita 1.7.0 o posterior. El guardado automático se activa al hacer una pausa de medio segundo, al cambiar de ventana o cada diez segundos si sigues escribiendo. **Guardar una copia** permite elegir otro archivo sin interrumpir la edición del original.

**[Copias de seguridad](docs/guia.md#recupera-una-historia-completa)** se abre con Ctrl+Alt+B desde Inicio o desde el editor. Lunita conserva las diez últimas copias automáticas de cada historia en este equipo. Puedes crear y conservar copias manuales, buscar por título o ruta y recuperar la historia en un archivo nuevo.

**Importar manuscrito** crea un proyecto independiente a partir de DOCX, TXT, RTF o un proyecto descomprimido de Scrivener. La conversión desde Scrivener es parcial y experimental. Se ha probado con datos sintéticos. Lee los [formatos admitidos y los límites de conversión](docs/formato-lun.md) antes de importar. Los archivos adjuntos se quedan en el original.

**[Exportar manuscrito](docs/guia.md#comparte-tu-manuscrito)** genera PDF, DOCX para Word y LibreOffice, EPUB con índice navegable, HTML, Markdown o texto. Revisa el orden y el recuento de palabras, firma con tu nombre o seudónimo y elige si quieres compartir los títulos de tus escenas. En **PDF → Portada y páginas** puedes elegir una plantilla, probar fuentes y ver una página de muestra. El diseño y la portada se guardan en la historia. El EPUB comparte la portada y mantiene el texto adaptable.

## Consumo de recursos

En una [prueba en X11 con renderizado por software](docs/mediciones.md#actividad-de-gpui-en-x11), Lunita 1.3.0 usó **163 MiB de RAM** al escribir en una escena de 50 000 palabras con el corrector activo. Durante las pausas, el consumo de CPU osciló entre **0 y 0,1 % de un núcleo**. Los resultados dependen del equipo y del controlador gráfico.

## Compilar y ejecutar en Linux

Se usa Rust estable con edición 2024. El mínimo declarado es 1.95 y se ha probado con 1.100.1. Hace falta una sesión gráfica X11 o Wayland, un controlador Vulkan u OpenGL compatible y las bibliotecas de desarrollo de la plataforma. En Debian o Ubuntu, una base para compilar es la siguiente.

```sh
sudo apt install build-essential patch python3 pkg-config cmake clang libpango1.0-dev libcairo2-dev poppler-utils libfontconfig1-dev \
  libx11-dev libxcb1-dev libxcb-xkb-dev libwayland-dev libxkbcommon-dev \
  libxkbcommon-x11-dev libasound2-dev libvulkan-dev
python3 scripts/package_linux.py --build-only
./target/release/lunita-studio
```

El comando anterior utiliza el mismo ajuste de GPUI que los paquetes para Linux. En X11 el temporizador de dibujo se detiene cuando la ventana está en reposo y vuelve a arrancar al recibir trabajo. Para comparar con GPUI original se puede usar `cargo run --locked --release`, que vuelve a generar el ejecutable en la misma ruta.

Si falla el controlador Vulkan, usa **Abrir con OpenGL** en el menú contextual del lanzador o añade `--opengl` antes de la ruta del proyecto. Para abrir una historia directamente, ejecuta `./target/release/lunita-studio "Mi historia.lun"`. El selector de archivos utiliza el portal del escritorio. También se pueden pegar rutas completas.

### Paquetes

```sh
python3 scripts/package_linux.py
python3 scripts/package_linux.py --release --tag v1.7.0 --jobs 2 --output dist/v1.7.0
python3 scripts/verify_linux.py --tag v1.7.0 --output dist/v1.7.0 --smoke --smoke-jobs 4
```

El primer comando crea un archivo `.tar.gz` para la arquitectura del equipo. Una vez extraído, `./Iniciar.sh` aplica los ajustes de memoria de AppImage. El segundo genera Flatpak y AppImage para Linux x86-64 con sus sumas SHA-256. El tercero compara los dos ejecutables y realiza pruebas gráficas en pantallas virtuales. En Ubuntu consulta los grupos `release` y `smoke` del [script de dependencias](scripts/linux_dependencies.sh). La [guía de publicación](docs/publicacion.md) explica cómo ensayar los paquetes y cómo funciona la publicación automática al subir una etiqueta.

## Desarrollo

La [arquitectura hexagonal](docs/arquitectura.md) mantiene la edición y los casos de uso independientes de GPUI y SQLite. El ejecutable conecta los adaptadores.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --features driver --locked -- -D warnings
cargo test --workspace --locked
```

Las [mediciones en Linux](docs/mediciones.md) incluyen memoria, CPU en reposo, escritura, navegación y pegados grandes. Se publican los datos sintéticos y las instrucciones para repetir las pruebas bajo Xvfb con renderizado por software.

La [revisión visual](design-qa.md) compara la propuesta con la aplicación en uso. Las fuentes, los iconos y la ilustración de Inicio se describen en los [créditos visuales](crates/ui/assets/README.md).
