# Lunita Studio para Linux

Esta es una versión inicial. Conserva una copia de tus textos importantes.

- En el paquete portátil, abre una terminal en la carpeta extraída y ejecuta `./lunita-studio`. Para abrir un manuscrito directamente, usa `./lunita-studio "Mi historia.lun"`.
- El paquete Debian añade Lunita Studio al menú de aplicaciones y permite elegirlo para abrir archivos `.lun`. Puedes instalar el archivo `.deb` con el instalador de software del sistema. Para desinstalarlo, quita el paquete `lunita-studio`.
- La interfaz requiere Vulkan y una sesión X11 o Wayland. En equipos sin un controlador de hardware compatible, Mesa puede usar renderizado por software.
- Al abrir, elige **Nueva historia**, **Abrir historia**, **Importar manuscrito** o el libro de ejemplo. Para volver a Inicio desde el editor, pulsa el logotipo de la luna o Ctrl+Mayús+W.
- Los proyectos de OpenWriting también pueden usar `.lun`. Usa **Importar manuscrito** para convertirlos a un archivo independiente. La importación omite adjuntos.

Lunita guarda preferencias y accesos recientes en `$XDG_CONFIG_HOME/lunita-studio` y el ejemplo editable en `$XDG_DATA_HOME/lunita-studio`. Si las variables no están definidas se usan `~/.config` y `~/.local/share`. Tus historias se guardan en la carpeta que elijas.

[Repositorio y guía](https://github.com/tuysh/Lunita-Studio)
