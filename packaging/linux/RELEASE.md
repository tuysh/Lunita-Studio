**Lunita Studio 1.2.1** corrige dos errores de la interfaz en Linux. Conserva el formato de los proyectos y tus preferencias.

- En elementary OS y otros escritorios con [botones de ventana a la izquierda](https://github.com/tuysh/Lunita-Studio/blob/v1.2.1/docs/img/cerrar-izquierda.png), la cabecera vuelve a coincidir con la barra de vistas y el índice. Si el botón de cerrar ocupa el lugar de la luna, encontrarás **Inicio** junto al nombre de la historia.
- El engranaje de **Preferencias** tiene el mismo tamaño y área de clic que los cuatro botones de la barra de vistas.

### Descargas para Linux x86-64

Elige un paquete. Los tres contienen el mismo ejecutable.

| Formato | Instalación o uso |
| --- | --- |
| AppImage | Dale permiso de ejecución y ábrelo. Si falta FUSE, ejecútalo con `--appimage-extract-and-run`. |
| DEB | En Ubuntu o Debian, usa el instalador de software o ejecuta `sudo apt install ./lunita-studio_1.2.1_amd64.deb`. |
| RPM | En Fedora y distribuciones compatibles, ejecuta `sudo dnf install ./lunita-studio-1.2.1-1.x86_64.rpm`. |

Necesitas X11 o Wayland, glibc 2.35 o posterior y un controlador Vulkan u OpenGL compatible. Si la ventana aparece en negro, elige **Abrir con OpenGL** en el menú contextual del lanzador o añade `--opengl` al comando de inicio.

Para comprobar la descarga, guarda también `SHA256SUMS` en la misma carpeta y ejecuta `sha256sum --ignore-missing --check SHA256SUMS`.

**Al actualizar** puedes abrir directamente los proyectos de las versiones 1.0.0, 1.1.0, 1.1.1 y 1.2.0. Para conservar la posición de los comentarios, edita los documentos anotados con Lunita 1.2.0 o posterior.

[Guía con capturas](https://github.com/tuysh/Lunita-Studio/blob/v1.2.1/docs/guia.md) · [Mediciones de rendimiento](https://github.com/tuysh/Lunita-Studio/blob/v1.2.1/docs/mediciones.md) · [Formatos y límites](https://github.com/tuysh/Lunita-Studio/blob/v1.2.1/docs/formato-lun.md)
