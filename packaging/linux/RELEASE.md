**Lunita Studio 1.3.0** llega a Linux en dos formatos. Flatpak se integra con el menú de aplicaciones y permite asociar los archivos `.lun` a Lunita. AppImage sigue disponible para llevar el editor contigo. Ambos contienen el mismo ejecutable y el corrector en español funciona sin conexión.

### Instalar en Linux x86-64

- **Flatpak**. Descarga el paquete y ábrelo con el instalador de software o ejecuta `flatpak install --user ./Lunita-Studio-1.3.0-x86_64.flatpak`. Inicia el editor desde el menú o con `flatpak run me.lunita.Studio`. La primera instalación puede descargar Freedesktop Platform y los controladores gráficos desde Flathub.
- **AppImage**. Activa el permiso de ejecución y abre el archivo. Si falta FUSE, usa `./Lunita-Studio-1.3.0-x86_64.AppImage --appimage-extract-and-run`.

Para verificar la descarga, guarda también `SHA256SUMS` en la misma carpeta y ejecuta `sha256sum --ignore-missing --check SHA256SUMS`.

### Si ya usabas Lunita

- Se conserva el formato de los manuscritos. Cierra la versión anterior antes de abrir la misma historia. Puedes seguir usando tus proyectos de la 1.2.0 sin convertirlos.
- El identificador del escritorio pasa a ser `me.lunita.Studio`. Si tenías un acceso anclado, vuelve a anclar la nueva entrada. Dejan de publicarse paquetes DEB y RPM. La instalación anterior se mantiene hasta que la desinstales.
- Flatpak y AppImage comparten las preferencias, los proyectos recientes y las copias de seguridad de Lunita con los permisos predeterminados. Conserva también una copia independiente de tus historias.
- Flatpak tiene acceso a Documentos y a las dos carpetas de datos y configuración de Lunita. Para editar una historia de otra ubicación, concede acceso a la carpeta que la contiene o copia el proyecto a Documentos. SQLite necesita crear archivos temporales junto al manuscrito.
- Este paquete se distribuye desde GitHub. Para actualizarlo descarga el siguiente `.flatpak` e instálalo sobre el anterior.

[Instalación y permisos](https://github.com/tuysh/Lunita-Studio/blob/v1.3.0/packaging/linux/LEEME.md) · [Guía con capturas](https://github.com/tuysh/Lunita-Studio/blob/v1.3.0/docs/guia.md)
