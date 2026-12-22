**Lunita Studio 1.5.0** facilita empezar una historia, seguir tu avance y encontrar el archivo que acabas de exportar.

- **Nueva historia** muestra la carpeta elegida y el nombre del archivo que Lunita guardará automáticamente. Pulsa **Cambiar…** para elegir otra carpeta.
- La barra lateral identifica las cuatro vistas del libro. Al pie del índice puedes fijar una meta de palabras y consultar tu progreso.
- El editor muestra el estado del guardado cuando hay espacio. Para escribir sin distracciones, usa el botón de concentración junto a **Aa** o pulsa **F11**.
- **Acceso rápido** permite buscar acciones con **Ctrl+Mayús+P**. Prueba a escribir «exportar a Word».
- **Exportar manuscrito** sustituye a **Compilar manuscrito** y conserva el atajo **Ctrl+Mayús+E**. Elige Word, PDF, EPUB, Web, Markdown o Texto. En el aviso de confirmación, pulsa **Ver en la carpeta** para localizar el archivo.
- Los formularios de creación y exportación se adaptan a ventanas pequeñas y a la interfaz ampliada.

### Instalar en Linux x86-64

- **Flatpak**. Descarga el paquete y ábrelo con el instalador de software o ejecuta `flatpak install --user ./Lunita-Studio-1.5.0-x86_64.flatpak`. Inicia el editor desde el menú o con `flatpak run me.lunita.Studio`. La primera instalación puede descargar Freedesktop Platform y los controladores gráficos desde Flathub.
- **AppImage**. Activa el permiso de ejecución y abre el archivo. Si falta FUSE, usa `./Lunita-Studio-1.5.0-x86_64.AppImage --appimage-extract-and-run`.

Para verificar la descarga, guarda también `SHA256SUMS` en la misma carpeta y ejecuta `sha256sum --ignore-missing --check SHA256SUMS`.

### Si ya usabas Lunita

- Se conserva el formato de los manuscritos. Cierra la versión anterior antes de abrir la misma historia. Puedes seguir usando tus proyectos de las series 1.2, 1.3 y 1.4 sin convertirlos.
- Se retira la compatibilidad con los proyectos de OpenWriting. Si tienes alguno, conserva el original y usa Lunita 1.3.2 para convertirlo a `.lun` antes de actualizar.
- Desde la versión 1.3.0, el identificador del escritorio es `me.lunita.Studio`. Si tenías un acceso anclado de la versión 1.2, vuelve a anclar la nueva entrada. La instalación anterior se mantiene hasta que la desinstales.
- Flatpak y AppImage comparten las preferencias, los proyectos recientes y las copias de seguridad de Lunita con los permisos predeterminados. Conserva también una copia independiente de tus historias.
- Flatpak tiene acceso a Documentos y a las dos carpetas de datos y configuración de Lunita. Para editar una historia de otra ubicación, concede acceso a la carpeta que la contiene o copia el proyecto a Documentos. SQLite necesita crear archivos temporales junto al manuscrito.
- Este paquete se distribuye desde GitHub. Para actualizarlo descarga el siguiente `.flatpak` e instálalo sobre el anterior.

[Instalación y permisos](https://github.com/tuysh/Lunita-Studio/blob/v1.5.0/packaging/linux/LEEME.md) · [Guía con capturas](https://github.com/tuysh/Lunita-Studio/blob/v1.5.0/docs/guia.md)
