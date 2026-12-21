**Lunita Studio 1.3.1** mantiene la barra de vistas en su sitio al abrir la Papelera. Mientras revisas los elementos eliminados, ninguna vista aparece seleccionada.

- Elige **Escribir**, **Fichas**, **Esquema** o **Atlas** para volver al proyecto desde la lista o desde una vista previa. También funcionan los atajos **Ctrl+1** a **Ctrl+4** y la paleta de comandos.
- Lunita vuelve al documento anterior si sigue disponible. Si lo eliminaste, selecciona el primer texto del manuscrito o la carpeta **Manuscrito** si no hay textos. Cambiar de vista deja intacto el contenido de la Papelera.
- **Esc** sigue llevando de la vista previa a la lista y de la lista al proyecto.

### Instalar en Linux x86-64

- **Flatpak**. Descarga el paquete y ábrelo con el instalador de software o ejecuta `flatpak install --user ./Lunita-Studio-1.3.1-x86_64.flatpak`. Inicia el editor desde el menú o con `flatpak run me.lunita.Studio`. La primera instalación puede descargar Freedesktop Platform y los controladores gráficos desde Flathub.
- **AppImage**. Activa el permiso de ejecución y abre el archivo. Si falta FUSE, usa `./Lunita-Studio-1.3.1-x86_64.AppImage --appimage-extract-and-run`.

Para verificar la descarga, guarda también `SHA256SUMS` en la misma carpeta y ejecuta `sha256sum --ignore-missing --check SHA256SUMS`.

### Si ya usabas Lunita

- Se conserva el formato de los manuscritos. Cierra la versión anterior antes de abrir la misma historia. Puedes seguir usando tus proyectos de las versiones 1.2 y 1.3.0 sin convertirlos.
- Desde la versión 1.3.0, el identificador del escritorio es `me.lunita.Studio`. Si tenías un acceso anclado de la versión 1.2, vuelve a anclar la nueva entrada. La instalación anterior se mantiene hasta que la desinstales.
- Flatpak y AppImage comparten las preferencias, los proyectos recientes y las copias de seguridad de Lunita con los permisos predeterminados. Conserva también una copia independiente de tus historias.
- Flatpak tiene acceso a Documentos y a las dos carpetas de datos y configuración de Lunita. Para editar una historia de otra ubicación, concede acceso a la carpeta que la contiene o copia el proyecto a Documentos. SQLite necesita crear archivos temporales junto al manuscrito.
- Este paquete se distribuye desde GitHub. Para actualizarlo descarga el siguiente `.flatpak` e instálalo sobre el anterior.

[Instalación y permisos](https://github.com/tuysh/Lunita-Studio/blob/v1.3.1/packaging/linux/LEEME.md) · [Guía con capturas](https://github.com/tuysh/Lunita-Studio/blob/v1.3.1/docs/guia.md)
