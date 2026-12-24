**Lunita Studio 1.7.0** permite ilustrar el manuscrito con imágenes PNG y JPEG. Arrastra una imagen al texto o usa **Aa → Insertar imagen**. Lunita elimina los metadatos y guarda la ilustración dentro del proyecto sin reducir su resolución.

Haz clic en la imagen para ajustar el ancho con **−** y **+** o alinearla a la izquierda, al centro o a la derecha. La altura se adapta para conservar las proporciones. Pulsa el porcentaje para recuperar el tamaño automático. Los ajustes se conservan al exportar a PDF, Word, EPUB y HTML.

### Instalar en Linux x86-64

- **Flatpak**. Descarga el paquete y ábrelo con el instalador de software o ejecuta `flatpak install --user ./Lunita-Studio-1.7.0-x86_64.flatpak`. Inicia el editor desde el menú o con `flatpak run me.lunita.Studio`. La primera instalación puede descargar Freedesktop Platform y los controladores gráficos desde Flathub.
- **AppImage**. Activa el permiso de ejecución y abre el archivo. Si falta FUSE, usa `./Lunita-Studio-1.7.0-x86_64.AppImage --appimage-extract-and-run`.

Para verificar la descarga, guarda también `SHA256SUMS` en la misma carpeta y ejecuta `sha256sum --ignore-missing --check SHA256SUMS`.

### Si ya usabas Lunita

- Puedes abrir tus proyectos anteriores directamente. **Antes de insertar la primera imagen**, usa **Guardar una copia** si necesitas seguir abriendo la historia con Lunita 1.6.1 o anterior. El primer guardado con imágenes actualiza el archivo `.lun` al formato 2.
- Si tienes un proyecto de OpenWriting, conserva el original y usa Lunita 1.3.2 para convertirlo a `.lun` antes de actualizar.
- Desde la versión 1.3.0, el identificador del escritorio es `me.lunita.Studio`. Si tenías un acceso anclado de la versión 1.2, vuelve a anclar la nueva entrada. La instalación anterior se mantiene hasta que la desinstales.
- Flatpak y AppImage comparten las preferencias, los proyectos recientes y las copias de seguridad de Lunita con los permisos predeterminados. Conserva también una copia independiente de tus historias.
- Flatpak tiene acceso a Documentos y a las dos carpetas de datos y configuración de Lunita. Para editar una historia de otra ubicación, concede acceso a la carpeta que la contiene o copia el proyecto a Documentos. SQLite necesita crear archivos temporales junto al manuscrito.
- Este paquete se distribuye desde GitHub. Para actualizarlo descarga el siguiente `.flatpak` e instálalo sobre el anterior.

[Instalación y permisos](https://github.com/tuysh/Lunita-Studio/blob/v1.7.0/packaging/linux/LEEME.md) · [Guía con capturas](https://github.com/tuysh/Lunita-Studio/blob/v1.7.0/docs/guia.md)
