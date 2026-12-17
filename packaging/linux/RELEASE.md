Lunita Studio 1.2.0 añade revisión ortográfica en español para Linux. Funciona en el equipo con Spellbook y el diccionario panhispánico RLA-ES. Puedes abrir los proyectos `.lun` de las versiones 1.0.0, 1.1.0 y 1.1.1.

### Revisa una escena o el libro entero

- **Revisar** o **F3** abre Ortografía. El menú **Esta escena** permite recorrer **Todo el manuscrito** siguiendo el árbol. La revisión incluye la prosa de las carpetas y deja fuera Investigación y Papelera.
- Un subrayado ondulado indica una posible falta. Una línea violeta señala una repetición. Usa el clic derecho o **Mayús+F10** para ver opciones. Puedes omitir una aparición y conservar las repeticiones intencionadas.
- **Añadir al diccionario** guarda los nombres propios en el archivo de esa historia. Si escribes una variante por error, Lunita puede sugerir la grafía guardada. El diccionario permite buscar, quitar y recuperar términos.
- **Autocorregir al escribir** es opcional. Se aplica al terminar una palabra con espacio o Intro. **Ctrl+Z** revierte el cambio. El texto pegado se revisa sin sustituirlo automáticamente.

El corrector es ortográfico. Palabras válidas como «vaya» y «valla» pueden exigir una lectura de la frase. El manuscrito permanece en tu equipo.

[Guía de revisión](https://github.com/tuysh/Lunita-Studio/blob/main/docs/guia.md#ortografía-y-autocorrección) · [Motor y diccionario](https://github.com/tuysh/Lunita-Studio/blob/main/crates/proofreading/assets/ORIGEN.md)

### Descargas para Linux x86-64

Elige un paquete. Los tres contienen el mismo ejecutable.

| Formato | Instalación o uso |
| --- | --- |
| AppImage | Dale permiso de ejecución y ábrelo. Si FUSE no está disponible, ejecútalo con `--appimage-extract-and-run`. |
| DEB | En Ubuntu o Debian, abre el archivo en el instalador de software o ejecuta `sudo apt install ./lunita-studio_1.2.0_amd64.deb`. |
| RPM | En Fedora y distribuciones compatibles, ejecuta `sudo dnf install ./lunita-studio-1.2.0-1.x86_64.rpm`. |

Se necesita una sesión X11 o Wayland, glibc 2.35 o posterior y un controlador Vulkan u OpenGL compatible. Si la ventana aparece en negro, elige **Abrir con OpenGL** en el menú contextual del lanzador o añade `--opengl` al comando de inicio.

Para comprobar tu descarga, guarda también `SHA256SUMS` en la misma carpeta y ejecuta `sha256sum --ignore-missing --check SHA256SUMS`.

### Antes de importar

Conserva una copia independiente. La importación de Scrivener es parcial y experimental. Usa el archivo `.scrivx` dentro de su carpeta y revisa el resultado. Los adjuntos permanecen en el original. También puedes importar TXT, RTF y proyectos de OpenWriting. Consulta los [formatos y límites](https://github.com/tuysh/Lunita-Studio/blob/main/docs/formato-lun.md).

La compilación reúne el manuscrito en texto, Markdown o HTML. El diseño de portadas y páginas y la personalización de PDF quedan pendientes.
