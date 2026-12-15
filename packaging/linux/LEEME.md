# Lunita Studio para Linux

Esta es una versión inicial. Conserva una copia de tus textos importantes.

- En el AppImage para Linux x86-64, activa el permiso de ejecución desde las propiedades del archivo. Al abrirlo se ejecuta sin instalarse. Si el sistema no tiene FUSE, usa `./Lunita-Studio-1.0.0-x86_64.AppImage --appimage-extract-and-run`. También se puede proporcionar la ruta de un .lun.
- El paquete RPM añade el programa al menú en Fedora y distribuciones compatibles. Puedes instalar la ruta local con `sudo dnf install ./lunita-studio-1.0.0-1.x86_64.rpm`.
- En el archivo .tar.gz para desarrolladores, abre una terminal en la carpeta extraída y ejecuta `./lunita-studio`. Para abrir un manuscrito directamente, usa `./lunita-studio "Mi historia.lun"`.
- El paquete Debian añade Lunita Studio al menú de aplicaciones y permite elegirlo para abrir archivos `.lun`. Puedes instalar el archivo `.deb` con el instalador de software del sistema. Para desinstalarlo, quita el paquete `lunita-studio`.
- Las tres descargas de la release incluyen el mismo ejecutable. Descarga también `SHA256SUMS` y ejecuta `sha256sum --ignore-missing --check SHA256SUMS` para verificar la que elegiste.
- Hace falta una sesión X11 o Wayland y un controlador gráfico compatible. Lunita da prioridad a Vulkan. Si la ventana aparece en negro, elige **Abrir con OpenGL** en el menú contextual del lanzador o ejecuta `lunita-studio --opengl`. Con AppImage usa `./Lunita-Studio-1.0.0-x86_64.AppImage --opengl`. Este cambio solo afecta a esa ejecución. En X11 con el controlador por software llvmpipe de Mesa 23.2.1 la aplicación lo hace automáticamente.
- Al abrir, elige **Nueva historia**, **Abrir historia**, **Importar manuscrito** o el libro de ejemplo. Para volver a Inicio desde el editor, pulsa el logotipo de la luna o Ctrl+Mayús+W.
- Pulsa F1 para ver y personalizar los atajos. F5 activa la escritura continua, F9 abre las instantáneas y F11 permite escribir en modo de concentración.
- **Importar manuscrito** crea una copia de texto UTF-8, RTF, proyectos de OpenWriting o proyectos de Scrivener. Para Scrivener, elige el archivo `.scrivx` de la carpeta completa y guarda el `.lun` fuera de ella. Esta conversión es parcial y experimental. Revisa el resultado y conserva los originales con sus adjuntos.

Lunita guarda preferencias y accesos recientes en `$XDG_CONFIG_HOME/lunita-studio` y el ejemplo editable en `$XDG_DATA_HOME/lunita-studio`. Si las variables no están definidas se usan `~/.config` y `~/.local/share`. Tus historias se guardan en la carpeta que elijas.

[Repositorio y guía](https://github.com/tuysh/Lunita-Studio)
