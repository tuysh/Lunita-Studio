**Lunita Studio 1.6.1** corrige un fallo visual al desplazarte hasta el inicio de un documento.

Si seguías desplazándote hacia arriba con el panel táctil o la rueda del ratón, algunas líneas desaparecían de la parte inferior del editor. Cuanto más rápido era el gesto, más líneas podían ocultarse. Ahora el editor mantiene todas las líneas visibles al llegar al límite. El fallo solo afectaba a la visualización y el texto guardado permanecía intacto.

### Instalar en Linux x86-64

- **Flatpak**. Descarga el paquete y ábrelo con el instalador de software o ejecuta `flatpak install --user ./Lunita-Studio-1.6.1-x86_64.flatpak`. Inicia el editor desde el menú o con `flatpak run me.lunita.Studio`. La primera instalación puede descargar Freedesktop Platform y los controladores gráficos desde Flathub.
- **AppImage**. Activa el permiso de ejecución y abre el archivo. Si falta FUSE, usa `./Lunita-Studio-1.6.1-x86_64.AppImage --appimage-extract-and-run`.

Para verificar la descarga, guarda también `SHA256SUMS` en la misma carpeta y ejecuta `sha256sum --ignore-missing --check SHA256SUMS`.

### Si ya usabas Lunita

- Se conserva el formato de los manuscritos. Cierra la versión anterior antes de abrir la misma historia. Puedes seguir usando tus proyectos de las series 1.2, 1.3, 1.4, 1.5 y 1.6 sin convertirlos.
- Si tienes un proyecto de OpenWriting, conserva el original y usa Lunita 1.3.2 para convertirlo a `.lun` antes de actualizar.
- Desde la versión 1.3.0, el identificador del escritorio es `me.lunita.Studio`. Si tenías un acceso anclado de la versión 1.2, vuelve a anclar la nueva entrada. La instalación anterior se mantiene hasta que la desinstales.
- Flatpak y AppImage comparten las preferencias, los proyectos recientes y las copias de seguridad de Lunita con los permisos predeterminados. Conserva también una copia independiente de tus historias.
- Flatpak tiene acceso a Documentos y a las dos carpetas de datos y configuración de Lunita. Para editar una historia de otra ubicación, concede acceso a la carpeta que la contiene o copia el proyecto a Documentos. SQLite necesita crear archivos temporales junto al manuscrito.
- Este paquete se distribuye desde GitHub. Para actualizarlo descarga el siguiente `.flatpak` e instálalo sobre el anterior.

[Instalación y permisos](https://github.com/tuysh/Lunita-Studio/blob/v1.6.1/packaging/linux/LEEME.md) · [Guía con capturas](https://github.com/tuysh/Lunita-Studio/blob/v1.6.1/docs/guia.md)
