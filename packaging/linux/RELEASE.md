Lunita Studio 1.1.0 da más espacio a las escenas y permite revisar el peso de cada parte del libro. Puedes abrir directamente las historias `.lun` de la versión 1.0.0.

### Novedades

- **Ventana e Inicio.** Minimiza, maximiza o cierra desde la barra de la ventana. Al cerrar con cambios pendientes, Lunita espera a que se guarden. Inicio dedica el espacio a tus ocho historias recientes y deja el ejemplo en **Abrir ejemplo**.
- **Proyecto.** Al desplegar carpetas, el faro se retira si le quita espacio al árbol. El objetivo del manuscrito se compacta en ventanas bajas.
- **Fichas y Esquema.** Las fichas conservan las secciones del libro. En el esquema puedes plegar una parte y seguir viendo su total de palabras y su meta. Si fijas una meta para la carpeta, tiene prioridad sobre la suma de las metas de sus hijos.
- **Editor.** El menú **Vista** reúne la escritura continua, la división y la concentración. En la vista dividida, el número del panel activo se repite junto al recuento. En concentración, **Salir · F11** queda a la vista.
- **Inspector.** Sinopsis y Notas tienen campos editables. El reloj indica cuántas instantáneas tiene la escena. Pulsa **F9** para crear una, compararla o recuperarla.
- **Lectura.** Mejor contraste en el tema oscuro, etiquetas neutras y numeración de escenas coherente entre el editor y las fichas. El tema se cambia en **Preferencias** o con **Ctrl+Mayús+L**.

[Ver capturas y guía de uso](https://github.com/tuysh/Lunita-Studio/blob/v1.1.0/docs/guia.md) · [Mediciones de Linux](https://github.com/tuysh/Lunita-Studio/blob/v1.1.0/docs/mediciones.md)

### Descargas para Linux x86-64

Elige un paquete. Los tres contienen el mismo ejecutable.

| Formato | Instalación o uso |
| --- | --- |
| AppImage | Dale permiso de ejecución y ábrelo. Si FUSE no está disponible, ejecútalo con `--appimage-extract-and-run`. |
| DEB | En Ubuntu o Debian, abre el archivo en el instalador de software o ejecuta `sudo apt install ./lunita-studio_1.1.0_amd64.deb`. |
| RPM | En Fedora y distribuciones compatibles, ejecuta `sudo dnf install ./lunita-studio-1.1.0-1.x86_64.rpm`. |

Se necesita una sesión X11 o Wayland, glibc 2.35 o posterior y un controlador Vulkan u OpenGL compatible. Si la ventana aparece en negro, elige **Abrir con OpenGL** en el menú contextual del lanzador o añade `--opengl` al comando de inicio.

Para comprobar tu descarga, guarda también `SHA256SUMS` en la misma carpeta y ejecuta `sha256sum --ignore-missing --check SHA256SUMS`.

### Antes de importar

Conserva una copia independiente. La importación de Scrivener es parcial y experimental. Usa el archivo `.scrivx` dentro de su carpeta y revisa el resultado. Los adjuntos permanecen en el original. También puedes importar TXT, RTF y proyectos de OpenWriting. Consulta los [formatos y límites](https://github.com/tuysh/Lunita-Studio/blob/v1.1.0/docs/formato-lun.md).

La compilación reúne el manuscrito en texto, Markdown o HTML. El diseño de portadas y páginas y la personalización de PDF quedan pendientes.
