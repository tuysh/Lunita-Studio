# Lunita Studio 1.2.0 para Linux

Lunita Studio guarda cada historia en un archivo local `.lun`. Puedes abrir directamente tus proyectos de las versiones 1.0.0, 1.1.0 y 1.1.1. Conserva una copia independiente de tus textos importantes.

## Instalación

Las tres descargas para Linux x86-64 incluyen el mismo ejecutable. Elige una. Para verificarla, descarga también `SHA256SUMS` y ejecuta `sha256sum --ignore-missing --check SHA256SUMS` en la carpeta de descargas.

- **AppImage**. Activa el permiso de ejecución desde las propiedades del archivo y ábrelo. Si falta FUSE, usa `./Lunita-Studio-1.2.0-x86_64.AppImage --appimage-extract-and-run`.
- **Debian o Ubuntu**. Abre el DEB con el instalador de software o ejecuta `sudo apt install ./lunita-studio_1.2.0_amd64.deb`.
- **Fedora y distribuciones compatibles**. Abre el RPM con el instalador de software o ejecuta `sudo dnf install ./lunita-studio-1.2.0-1.x86_64.rpm`.

Los paquetes DEB y RPM añaden Lunita al menú de aplicaciones y permiten elegirla para abrir archivos `.lun`. Para desinstalarla, quita el paquete `lunita-studio`. Si compilaste el archivo `.tar.gz` para desarrollo, ejecuta `./lunita-studio` en la carpeta extraída.

Hace falta una sesión X11 o Wayland y un controlador gráfico compatible. Lunita da prioridad a Vulkan. Si la ventana aparece en negro, elige **Abrir con OpenGL** en el menú contextual del lanzador o ejecuta `lunita-studio --opengl`. Con AppImage usa `./Lunita-Studio-1.2.0-x86_64.AppImage --opengl`. El cambio solo afecta a esa ejecución. En X11 con el controlador por software llvmpipe de Mesa 23.2.1 la aplicación lo hace automáticamente.

## Primera sesión

- Para empezar, elige **Nueva historia**, **Abrir historia** o el ejemplo editable *La última marea* (Ctrl+E). También puedes abrir una historia desde la terminal con `lunita-studio "Mi historia.lun"`.
- En **Vista** puedes elegir una escena, escritura continua (F5), editor dividido (Ctrl+Alt+D) o concentración (F11). Pulsa **Esc** para salir de concentración. F9 abre las instantáneas de la escena.
- **Revisar** o **F3** abre Ortografía. Usa **Esta escena** para cambiar a **Todo el manuscrito**. Con las flechas arriba y abajo eliges una sugerencia y con **Intro** la aplicas. **Mayús+F3** vuelve al aviso anterior. **Esc** cierra el panel.
- Haz clic derecho en una palabra subrayada o pulsa **Mayús+F10**. Puedes corregirla, omitir una aparición o guardarla en el diccionario de esta historia. **Conservar repetición** permite mantener un énfasis intencionado durante la revisión.
- En **Preferencias** puedes activar **Autocorregir al escribir**. Al pulsar espacio o Intro, Lunita corrige erratas frecuentes y ofrece **Deshacer** con **Ctrl+Z**. El texto pegado se conserva. La ortografía en español funciona sin conexión mediante Spellbook y RLA-ES. Las sugerencias requieren tu criterio, especialmente en palabras válidas con distintos sentidos.
- **Papelera** conserva los elementos hasta que los restaures o elimines. Puedes leer y copiar el texto de una escena antes de restaurarla. **Vaciar papelera…** pide confirmación e incluye las instantáneas. Si escribiste en la propia carpeta con una versión anterior, elige **Recuperar en Investigación**.
- **Preferencias** reúne el tema oscuro, la escala y la reducción de movimiento. Pulsa **F1** para ver y personalizar atajos, por ejemplo si el escritorio ya usa Ctrl+Alt+D.
- El logotipo de la luna o **Ctrl+Mayús+W** te devuelven a Inicio. Usa la **X de la ventana** o **Ctrl+Q** para salir. Lunita espera a guardar los cambios pendientes. Si el guardado falla, reinténtalo o elige **Guardar una copia** en otra ubicación.

**Importar manuscrito** crea un proyecto nuevo a partir de texto UTF-8, RTF, OpenWriting o Scrivener. Para Scrivener, elige el archivo `.scrivx` de la carpeta completa y guarda el `.lun` fuera de ella. Esta conversión es parcial y experimental. Revisa el resultado y conserva los originales con sus adjuntos.

Lunita guarda preferencias y accesos recientes en `$XDG_CONFIG_HOME/lunita-studio` y el ejemplo editable en `$XDG_DATA_HOME/lunita-studio`. Si las variables no están definidas se usan `~/.config` y `~/.local/share`. Tus historias se guardan en la carpeta que elijas.

[Guía con capturas](https://github.com/tuysh/Lunita-Studio/blob/main/docs/guia.md) · [Repositorio](https://github.com/tuysh/Lunita-Studio)
