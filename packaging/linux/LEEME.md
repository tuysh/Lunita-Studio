# Lunita Studio 1.2.1 para Linux

Lunita Studio guarda cada historia en un archivo local `.lun`. Puedes abrir directamente tus proyectos de las versiones 1.0.0, 1.1.0, 1.1.1 y 1.2.0. Conserva una copia independiente de tus textos importantes.

## Instalación

Las tres descargas para Linux x86-64 incluyen el mismo ejecutable. Elige una. Para verificarla, descarga también `SHA256SUMS` y ejecuta `sha256sum --ignore-missing --check SHA256SUMS` en la carpeta de descargas.

- **AppImage**. Activa el permiso de ejecución desde las propiedades del archivo y ábrelo. Si falta FUSE, usa `./Lunita-Studio-1.2.1-x86_64.AppImage --appimage-extract-and-run`.
- **Debian o Ubuntu**. Abre el DEB con el instalador de software o ejecuta `sudo apt install ./lunita-studio_1.2.1_amd64.deb`.
- **Fedora y distribuciones compatibles**. Abre el RPM con el instalador de software o ejecuta `sudo dnf install ./lunita-studio-1.2.1-1.x86_64.rpm`.

Los paquetes DEB y RPM añaden Lunita al menú de aplicaciones y permiten elegirla para abrir archivos `.lun`. Para desinstalarla, quita el paquete `lunita-studio`. Si compilaste el archivo `.tar.gz` para desarrollo, ejecuta `./lunita-studio` en la carpeta extraída.

Hace falta una sesión X11 o Wayland y un controlador gráfico compatible. Lunita da prioridad a Vulkan. Si la ventana aparece en negro, elige **Abrir con OpenGL** en el menú contextual del lanzador o ejecuta `lunita-studio --opengl`. Con AppImage usa `./Lunita-Studio-1.2.1-x86_64.AppImage --opengl`. El cambio solo afecta a esa ejecución. En X11 con el controlador por software llvmpipe de Mesa 23.2.1 la aplicación lo hace automáticamente.

## Primera sesión

- Para empezar, elige **Nueva historia**, **Abrir historia** o el ejemplo editable *La última marea* (Ctrl+E). También puedes abrir una historia desde la terminal con `lunita-studio "Mi historia.lun"`.
- Usa la barra vertical para cambiar entre **Escribir**, **Fichas**, **Esquema** y **Atlas** (Ctrl+1 a Ctrl+4). Puedes ocultarla en **Preferencias → Barra de vistas**. Las flechas del índice o Ctrl+Mayús+B pliegan el árbol del proyecto.
- En el menú superior **Escribir** puedes elegir una escena, escritura continua (F5), editor dividido (Ctrl+Mayús+D) o concentración (F11). El menú lleva el nombre de la vista actual. Pulsa **Esc** para salir de concentración. F7 muestra el Inspector y F9 abre las instantáneas de la escena.
- Al seleccionar unas palabras puedes darles formato o comentar el pasaje. Esc oculta las herramientas sin soltar la selección. **Aa** permite ajustar la tipografía, el tamaño y el espaciado.
- Pulsa **Ctrl+4** para ver el Atlas de personajes, lugares y tramas. El mapa de escenas permite editar los vínculos. **Ctrl+5** abre el progreso diario, el historial y el temporizador.
- **Ctrl+P** busca títulos y carpetas en la historia. **Ctrl+Mayús+P** busca comandos, por ejemplo *diccionario* o *temporizador*.
- Selecciona una frase y pulsa **Ctrl+Alt+M** para comentarla. Guarda con **Ctrl+Intro**. En **Ctrl+Mayús+M** puedes buscar comentarios, abrir sus pasajes y resolverlos. Para mantener su posición, edita los documentos anotados con Lunita 1.2.0 o posterior.
- Abre **Aa → Revisar** o pulsa **F3** para revisar la ortografía. Usa **Esta escena** para cambiar a **Todo el manuscrito**. Con las flechas arriba y abajo eliges una sugerencia y con **Intro** la aplicas. **Mayús+F3** vuelve al aviso anterior. **Esc** cierra el panel.
- Haz clic derecho en una palabra subrayada o pulsa **Mayús+F10**. Puedes corregirla, omitir una aparición o guardarla en el diccionario de esta historia. **Conservar repetición** permite mantener un énfasis intencionado durante la revisión.
- En **Preferencias** puedes activar **Autocorregir al escribir**. Al pulsar espacio o Intro, Lunita corrige erratas frecuentes y ofrece **Deshacer** con **Ctrl+Z**. El texto pegado se conserva. La ortografía en español funciona sin conexión mediante Spellbook y RLA-ES. Las sugerencias requieren tu criterio, especialmente en palabras válidas con distintos sentidos.
- **Papelera** conserva los elementos hasta que los restaures o elimines. Puedes leer y copiar el texto de una escena antes de restaurarla. **Vaciar papelera…** pide confirmación e incluye las instantáneas. Si escribiste en la propia carpeta con una versión anterior, elige **Recuperar en Investigación**.
- **Preferencias** reúne el tema oscuro, la escala y la reducción de movimiento. Pulsa **F1** para consultar o cambiar atajos.
- El logotipo de la luna o **Ctrl+Mayús+W** te devuelven a Inicio. Usa la **X de la ventana** o **Ctrl+Q** para salir. Lunita espera a guardar los cambios pendientes. Si el guardado falla, reinténtalo o elige **Guardar una copia** en otra ubicación.

**Importar manuscrito** crea un proyecto nuevo a partir de DOCX, texto UTF-8, RTF, OpenWriting o Scrivener. Para Word se convierten el texto, los títulos y los estilos básicos. Los comentarios y el diseño de página se quedan en el original. Para Scrivener, elige el archivo `.scrivx` de la carpeta completa y guarda el `.lun` fuera de ella. Esta conversión es parcial y experimental. Revisa el resultado y conserva los originales con sus adjuntos.

**Compilar manuscrito** (**Ctrl+Mayús+E**) permite preparar un DOCX para Word o LibreOffice, un EPUB 3 con índice, HTML, Markdown o texto. Puedes indicar tu nombre o seudónimo y ocultar los títulos de trabajo. Revisa el índice antes de guardar. Las notas, comentarios, elementos de Investigación y documentos en la Papelera se quedan en el proyecto.

## Dónde se guardan los datos

**Ctrl+Alt+B** abre las copias de seguridad. Si hubo cambios se crea una copia automática cada 15 minutos y al dejar la historia. Puedes cambiar esta opción o hacer copias manuales. Se conservan diez automáticas por ruta y todas las manuales en `$XDG_DATA_HOME/lunita-studio/copias`. Recuperar crea un archivo nuevo. El proyecto y sus copias contienen información privada sin cifrar. Guarda también una copia en otro dispositivo.

Lunita guarda preferencias y accesos recientes en `$XDG_CONFIG_HOME/lunita-studio` y el ejemplo editable en `$XDG_DATA_HOME/lunita-studio`. Si las variables no están definidas se usan `~/.config` y `~/.local/share`. Tus historias se guardan en la carpeta que elijas.

[Guía con capturas](https://github.com/tuysh/Lunita-Studio/blob/v1.2.1/docs/guia.md) · [Repositorio](https://github.com/tuysh/Lunita-Studio)
