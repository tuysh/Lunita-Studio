Lunita Studio 1.1.1 corrige un problema que permitía escribir directamente en **Papelera**. Puedes seguir abriendo tus proyectos `.lun` de las versiones 1.0.0 y 1.1.0.

### Recupera tus escenas

- La [Papelera](https://github.com/tuysh/Lunita-Studio/blob/v1.1.1/docs/img/papelera.png) muestra las escenas, carpetas y referencias descartadas. Conserva su contenido al cerrar el proyecto. No se vacía automáticamente.
- Abre una escena en [solo lectura](https://github.com/tuysh/Lunita-Studio/blob/v1.1.1/docs/img/papelera-lectura.png) para buscar o copiar un pasaje. **Restaurar** devuelve la escena al proyecto con sus notas e instantáneas. También puedes restaurar una carpeta completa.
- Puedes eliminar un elemento o usar **Vaciar papelera…**. Antes de borrar, Lunita muestra cuántos elementos e instantáneas se perderán. **Esc** cancela la acción. Tras confirmar, el borrado es definitivo.

### Si escribiste en la propia Papelera

El texto anterior queda protegido, incluso al vaciar la papelera. Pulsa **Recuperar en Investigación** para moverlo a un documento editable junto con sus notas e instantáneas.

[Guía con capturas](https://github.com/tuysh/Lunita-Studio/blob/v1.1.1/docs/guia.md#recupera-una-escena)

### Descargas para Linux x86-64

Elige un paquete. Los tres contienen el mismo ejecutable.

| Formato | Instalación o uso |
| --- | --- |
| AppImage | Dale permiso de ejecución y ábrelo. Si FUSE no está disponible, ejecútalo con `--appimage-extract-and-run`. |
| DEB | En Ubuntu o Debian, abre el archivo en el instalador de software o ejecuta `sudo apt install ./lunita-studio_1.1.1_amd64.deb`. |
| RPM | En Fedora y distribuciones compatibles, ejecuta `sudo dnf install ./lunita-studio-1.1.1-1.x86_64.rpm`. |

Se necesita una sesión X11 o Wayland, glibc 2.35 o posterior y un controlador Vulkan u OpenGL compatible. Si la ventana aparece en negro, elige **Abrir con OpenGL** en el menú contextual del lanzador o añade `--opengl` al comando de inicio.

Para comprobar tu descarga, guarda también `SHA256SUMS` en la misma carpeta y ejecuta `sha256sum --ignore-missing --check SHA256SUMS`.

### Antes de importar

Conserva una copia independiente. La importación de Scrivener es parcial y experimental. Usa el archivo `.scrivx` dentro de su carpeta y revisa el resultado. Los adjuntos permanecen en el original. También puedes importar TXT, RTF y proyectos de OpenWriting. Consulta los [formatos y límites](https://github.com/tuysh/Lunita-Studio/blob/v1.1.1/docs/formato-lun.md).

La compilación reúne el manuscrito en texto, Markdown o HTML. El diseño de portadas y páginas y la personalización de PDF quedan pendientes.
