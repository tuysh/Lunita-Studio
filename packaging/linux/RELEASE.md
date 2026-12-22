**Lunita Studio 1.6.0** estrena una ventana de ajustes y facilita distinguir las carpetas de los escritos en el índice.

- **Ajustes** se abre con el engranaje o con **Ctrl + coma**. Elige entre Apariencia, Escritura, Ortografía, Copias de seguridad y Atajos. En ventanas pequeñas, pulsa el nombre de la sección para cambiar de una a otra.
- Los **interruptores** permiten activar el tema oscuro, la autocorrección y las copias automáticas, entre otras opciones. Los cambios se guardan al momento. Pulsa **Listo** o **Esc** para volver al manuscrito.
- En **Escritura** puedes probar la tipografía, el tamaño y el interlineado en un texto de muestra.
- En el **índice**, una pluma identifica el manuscrito, las carpetas se abren y se cierran y cada escrito tiene una hoja con líneas. Pasa el cursor sobre un título para ver el nombre completo y saber si es una carpeta o un texto.

### Instalar en Linux x86-64

- **Flatpak**. Descarga el paquete y ábrelo con el instalador de software o ejecuta `flatpak install --user ./Lunita-Studio-1.6.0-x86_64.flatpak`. Inicia el editor desde el menú o con `flatpak run me.lunita.Studio`. La primera instalación puede descargar Freedesktop Platform y los controladores gráficos desde Flathub.
- **AppImage**. Activa el permiso de ejecución y abre el archivo. Si falta FUSE, usa `./Lunita-Studio-1.6.0-x86_64.AppImage --appimage-extract-and-run`.

Para verificar la descarga, guarda también `SHA256SUMS` en la misma carpeta y ejecuta `sha256sum --ignore-missing --check SHA256SUMS`.

### Si ya usabas Lunita

- Se conserva el formato de los manuscritos. Cierra la versión anterior antes de abrir la misma historia. Puedes seguir usando tus proyectos de las series 1.2, 1.3, 1.4 y 1.5 sin convertirlos.
- Si tienes un proyecto de OpenWriting, conserva el original y usa Lunita 1.3.2 para convertirlo a `.lun` antes de actualizar.
- Desde la versión 1.3.0, el identificador del escritorio es `me.lunita.Studio`. Si tenías un acceso anclado de la versión 1.2, vuelve a anclar la nueva entrada. La instalación anterior se mantiene hasta que la desinstales.
- Flatpak y AppImage comparten las preferencias, los proyectos recientes y las copias de seguridad de Lunita con los permisos predeterminados. Conserva también una copia independiente de tus historias.
- Flatpak tiene acceso a Documentos y a las dos carpetas de datos y configuración de Lunita. Para editar una historia de otra ubicación, concede acceso a la carpeta que la contiene o copia el proyecto a Documentos. SQLite necesita crear archivos temporales junto al manuscrito.
- Este paquete se distribuye desde GitHub. Para actualizarlo descarga el siguiente `.flatpak` e instálalo sobre el anterior.

[Instalación y permisos](https://github.com/tuysh/Lunita-Studio/blob/v1.6.0/packaging/linux/LEEME.md) · [Guía con capturas](https://github.com/tuysh/Lunita-Studio/blob/v1.6.0/docs/guia.md)
