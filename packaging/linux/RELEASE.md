Lunita Studio es un editor de escritorio en español para escribir y organizar historias en Linux. Cada historia es un archivo local `.lun`. Puedes empezar con **Nueva historia**, abrir una existente o explorar el ejemplo editable *La última marea*.

### Descargas para Linux de 64 bits (x86-64)

Elige un solo paquete según tu distribución.

| Formato | Cómo usarlo |
| --- | --- |
| AppImage | Dale permiso de ejecución y ábrelo. Si FUSE no está disponible, ejecútalo con `--appimage-extract-and-run`. |
| DEB | Para Ubuntu o Debian. Abre el archivo en el instalador de software o instala la ruta local con `sudo apt install ./archivo.deb`. |
| RPM | Para Fedora y distribuciones compatibles. Abre el paquete o instala la ruta local con `sudo dnf install ./archivo.rpm`. |

Se necesita una sesión X11 o Wayland, glibc 2.35 o posterior y un controlador Vulkan u OpenGL compatible. Si la ventana aparece en negro, elige **Abrir con OpenGL** en el menú contextual del lanzador o añade `--opengl` al comando de inicio.

`SHA256SUMS` contiene las huellas de las tres descargas. Para comprobar la que elegiste, descarga también ese archivo y ejecuta `sha256sum --ignore-missing --check SHA256SUMS` en la misma carpeta.

### Dentro de Lunita

- Trabaja con un árbol de escenas, fichas, esquema, notas, sinopsis, etiquetas y metas de escritura.
- Pulsa F5 para recorrer el manuscrito en continuo, Ctrl+Alt+D para dividir el editor o F11 para concentrarte. F1 abre los atajos.
- Guarda instantáneas con F9 y recupera una versión anterior sin perder la que estabas escribiendo.
- El autoguardado se activa después de una pausa, durante la escritura prolongada y al cambiar de ventana.

### Antes de traer un manuscrito

Conserva una copia independiente. La importación de Scrivener es parcial y experimental, con pruebas sobre proyectos sintéticos. Usa el archivo `.scrivx` dentro de su carpeta y revisa el resultado. Los adjuntos permanecen en el original. También puedes importar TXT, RTF y proyectos de OpenWriting.

Puedes reunir el manuscrito en texto, Markdown o HTML. El diseño de portadas y páginas y la personalización de PDF quedan pendientes.

[Guía de uso](https://github.com/tuysh/Lunita-Studio#primeros-pasos) · [Formatos y límites](https://github.com/tuysh/Lunita-Studio/blob/main/docs/formato-lun.md) · [Mediciones](https://github.com/tuysh/Lunita-Studio/blob/main/docs/mediciones.md)
