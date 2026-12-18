**Lunita Studio 1.2.0** reúne planificación, escritura y revisión en un proyecto local `.lun`. Puedes probar todas las novedades con *La última marea* desde Inicio con **Ctrl+E**. El corrector funciona en español sin conexión.

### Una página más despejada

- La nueva [página de escritura](https://github.com/tuysh/Lunita-Studio/blob/v1.2.0/docs/img/escritura.png) alinea el título con el margen del texto. La barra vertical cambia entre **Escribir**, **Fichas**, **Esquema** y **Atlas**. Puedes ocultarla en **Preferencias → Barra de vistas** y seguir cambiando de vista desde el menú superior o con **Ctrl+1** a **Ctrl+4**.
- Al [seleccionar una frase](https://github.com/tuysh/Lunita-Studio/blob/v1.2.0/docs/img/seleccion.png) aparecen negrita, cursiva, subrayado y comentario. **Esc** oculta la barra y mantiene la selección. **Aa** reúne las opciones de letra, espaciado, formato y revisión.
- [Inicio](https://github.com/tuysh/Lunita-Studio/blob/v1.2.0/docs/img/inicio.png) da paso a [tus historias](https://github.com/tuysh/Lunita-Studio/blob/v1.2.0/docs/img/recientes.png) en cuanto tienes proyectos recientes. Puedes retomar un libro por su título, fecha y avance.
- Si empiezas de cero, el Inspector se abre con **F7**. Al actualizar se respetan tus preferencias. El atajo principal para dividir el editor pasa a **Ctrl+Mayús+D**, porque algunos escritorios reservan Ctrl+Alt+D para ocultar las ventanas.

### Organiza y escribe

- En el **Atlas** (**Ctrl+4**) conecta personajes, lugares y tramas con las escenas en que aparecen. El [mapa de escenas](https://github.com/tuysh/Lunita-Studio/blob/v1.2.0/docs/img/mapa-escenas.png) permite revisar esas relaciones y editarlas sin abrir cada capítulo.
- **Progreso** (**Ctrl+5**) muestra una meta diaria opcional, el saldo semanal y la racha de escritura. Inicia una sesión de 1 a 180 minutos y ponla en pausa cuando quieras.
- Abre una escena por título o carpeta con **Ctrl+P**. Con **Ctrl+Mayús+P** puedes buscar una función con palabras como *temporizador*, *diccionario* o *exportar*.

### Revisa sin perder tu voz

- **F3** recorre las posibles faltas y repeticiones de una escena o del manuscrito. Puedes pedir sugerencias con clic derecho o **Mayús+F10**, omitir una aparición o guardar un nombre en el diccionario de tu historia.
- **Autocorregir al escribir** es opcional. Corrige erratas frecuentes al pulsar espacio o Intro. **Ctrl+Z** revierte la sustitución y los pegados se mantienen intactos. [Spellbook y RLA-ES](https://github.com/tuysh/Lunita-Studio/blob/v1.2.0/crates/proofreading/assets/ORIGEN.md) proporcionan el corrector ortográfico. Una palabra válida en un contexto equivocado puede pasar inadvertida.
- Selecciona una frase y pulsa **Ctrl+Alt+M** para dejar un [comentario](https://github.com/tuysh/Lunita-Studio/blob/v1.2.0/docs/img/comentarios.png). Con **Ctrl+Mayús+M** puedes buscarlo, volver al pasaje, resolverlo o vincularlo de nuevo. Los comentarios son privados al compilar.

### Comparte y protege el manuscrito

- **Ctrl+Mayús+O** importa DOCX, TXT, RTF, OpenWriting o una carpeta de Scrivener desde su archivo `.scrivx`. Revisa el resultado y guarda el original. La importación de Scrivener es parcial y experimental. La conversión de Word preserva texto, títulos y formato básico y deja fuera objetos, diseño de página y comentarios.
- **Ctrl+Mayús+E** permite revisar el índice y el recuento, firmar el libro, incluir u ocultar títulos de escena y generar **DOCX, EPUB 3, HTML, Markdown o texto**. La maquetación de portadas, páginas y PDF queda para una etapa posterior.
- Al pegar y deshacer fragmentos muy grandes varias veces, Lunita reutiliza memoria entre guardados. En X11 espera a recibir todos los bloques de texto de la aplicación de origen, incluso si hay una pausa entre ellos. Si se interrumpe la transferencia, Lunita conserva la selección y muestra un aviso.
- **Ctrl+Alt+B** abre las copias de seguridad desde Inicio o el editor. Con la opción automática activa, Lunita guarda una copia si hubo cambios cada 15 minutos y al dejar la historia. Conserva las diez últimas por ruta y todas las manuales. La recuperación crea otro archivo.
- Al vaciar la Papelera verás también los comentarios y vínculos del Atlas que se eliminarán. Los archivos `.lun` y sus copias incluyen los textos privados y se guardan sin cifrar. Conserva una copia independiente en otro dispositivo.

### Descargas para Linux x86-64

Elige un paquete. Los tres contienen el mismo ejecutable.

| Formato | Instalación o uso |
| --- | --- |
| AppImage | Dale permiso de ejecución y ábrelo. Si falta FUSE, ejecútalo con `--appimage-extract-and-run`. |
| DEB | En Ubuntu o Debian, usa el instalador de software o ejecuta `sudo apt install ./lunita-studio_1.2.0_amd64.deb`. |
| RPM | En Fedora y distribuciones compatibles, ejecuta `sudo dnf install ./lunita-studio-1.2.0-1.x86_64.rpm`. |

Necesitas X11 o Wayland, glibc 2.35 o posterior y un controlador Vulkan u OpenGL compatible. Si la ventana aparece en negro, elige **Abrir con OpenGL** en el menú contextual del lanzador o añade `--opengl` al comando de inicio.

Para comprobar la descarga, guarda también `SHA256SUMS` en la misma carpeta y ejecuta `sha256sum --ignore-missing --check SHA256SUMS`.

**Al actualizar** puedes abrir directamente los proyectos de las versiones 1.0.0, 1.1.0 y 1.1.1. Para conservar la posición de los comentarios, edita los documentos anotados con Lunita 1.2.0 o posterior.

[Guía con capturas](https://github.com/tuysh/Lunita-Studio/blob/v1.2.0/docs/guia.md) · [Mediciones de rendimiento](https://github.com/tuysh/Lunita-Studio/blob/v1.2.0/docs/mediciones.md) · [Formatos y límites](https://github.com/tuysh/Lunita-Studio/blob/v1.2.0/docs/formato-lun.md)
