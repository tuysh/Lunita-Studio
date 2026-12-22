**Lunita Studio 1.4.0** incorpora la exportación a PDF con diseño de página y portadas para PDF y EPUB.

Abre **Compilar manuscrito** con **Ctrl+Mayús+E**. En **PDF → Portada y páginas** puedes preparar el libro y ver una página de muestra antes de exportarlo.

- Elige una plantilla de novela, manuscrito para revisión o letra grande. Ajusta la fuente, el papel, los márgenes, la sangría y el espaciado.
- Configura la cabecera y el pie con el título, la autoría, la sección o el número de página. La numeración empieza después de la portada.
- Selecciona o arrastra un JPEG o PNG. El diseño y la portada se guardan dentro del proyecto. El EPUB comparte la portada y conserva el texto adaptable.
- Añade una dedicatoria y personaliza los estilos con el subconjunto opcional de HTML y CSS.
- Los gestores de archivos compatibles pueden mostrar la portada como miniatura del proyecto. En Flatpak puede ser necesario habilitar el acceso a la caché de miniaturas.

### Instalar en Linux x86-64

- **Flatpak**. Descarga el paquete y ábrelo con el instalador de software o ejecuta `flatpak install --user ./Lunita-Studio-1.4.0-x86_64.flatpak`. Inicia el editor desde el menú o con `flatpak run me.lunita.Studio`. La primera instalación puede descargar Freedesktop Platform y los controladores gráficos desde Flathub.
- **AppImage**. Activa el permiso de ejecución y abre el archivo. Si falta FUSE, usa `./Lunita-Studio-1.4.0-x86_64.AppImage --appimage-extract-and-run`.

Para verificar la descarga, guarda también `SHA256SUMS` en la misma carpeta y ejecuta `sha256sum --ignore-missing --check SHA256SUMS`.

### Si ya usabas Lunita

- Se conserva el formato de los manuscritos. Cierra la versión anterior antes de abrir la misma historia. Puedes seguir usando tus proyectos de las series 1.2 y 1.3 sin convertirlos.
- Se retira la compatibilidad con los proyectos de OpenWriting. Si tienes alguno, conserva el original y usa Lunita 1.3.2 para convertirlo a `.lun` antes de actualizar.
- Desde la versión 1.3.0, el identificador del escritorio es `me.lunita.Studio`. Si tenías un acceso anclado de la versión 1.2, vuelve a anclar la nueva entrada. La instalación anterior se mantiene hasta que la desinstales.
- Flatpak y AppImage comparten las preferencias, los proyectos recientes y las copias de seguridad de Lunita con los permisos predeterminados. Conserva también una copia independiente de tus historias.
- Flatpak tiene acceso a Documentos y a las dos carpetas de datos y configuración de Lunita. Para editar una historia de otra ubicación, concede acceso a la carpeta que la contiene o copia el proyecto a Documentos. SQLite necesita crear archivos temporales junto al manuscrito.
- Este paquete se distribuye desde GitHub. Para actualizarlo descarga el siguiente `.flatpak` e instálalo sobre el anterior.

[Instalación y permisos](https://github.com/tuysh/Lunita-Studio/blob/v1.4.0/packaging/linux/LEEME.md) · [Guía con capturas](https://github.com/tuysh/Lunita-Studio/blob/v1.4.0/docs/guia.md)
