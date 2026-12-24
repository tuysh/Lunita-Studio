# Lunita Studio 1.7.0 para Linux

Cada historia es un archivo local `.lun`. Los proyectos de 1.0.0, 1.1.0, 1.1.1, 1.2.0, 1.2.1, 1.3.0, 1.3.1, 1.3.2, 1.4.0, 1.5.0, 1.6.0 y 1.6.1 se pueden abrir directamente. Antes de insertar la primera imagen, guarda una copia si necesitas abrir el proyecto en Lunita 1.6.1 o anterior.

## Instalación

Elige una de las dos descargas para Linux x86-64. Si también descargas `SHA256SUMS`, comprueba el archivo con `sha256sum --ignore-missing --check SHA256SUMS` desde la carpeta de descargas.

### Flatpak

Abre el paquete con el instalador de software o ejecuta estos comandos desde la carpeta de descargas.

```sh
flatpak install --user ./Lunita-Studio-1.7.0-x86_64.flatpak
flatpak run me.lunita.Studio
```

Si aún no tienes Flatpak, consulta las [instrucciones para tu distribución](https://flatpak.org/setup/). El instalador puede descargar Freedesktop Platform 26.08 y sus controladores desde Flathub. La aplicación se distribuye como archivo independiente en GitHub. Para actualizarla, descarga el nuevo paquete y repite la instalación con su nombre.

Lunita funciona sin conexión. El paquete admite Wayland y X11, aceleración gráfica y acceso a Documentos. También utiliza los dos directorios de Lunita que guardan preferencias, recientes y copias. Evita abrir el mismo manuscrito en dos ediciones simultáneamente.

Si una historia aparece en **Recientes** y Flatpak no consigue abrirla, comprueba primero su ubicación en el gestor de archivos. Para historias fuera de Documentos, puedes permitir el acceso a una carpeta concreta. Cierra Lunita y sustituye la ruta de este ejemplo por la ubicación de tus historias. El permiso se mantiene entre sesiones.

```sh
flatpak override --user --filesystem="$HOME/Mis novelas" me.lunita.Studio
```

El acceso a un único archivo desde el selector del sistema puede ser insuficiente para crear el diario de SQLite. Para importar un proyecto de Scrivener, Lunita necesita poder leer la carpeta completa. También puedes copiar tus documentos a Documentos o usar AppImage.

### AppImage

Activa el permiso de ejecución desde las propiedades del archivo o ejecuta lo siguiente.

```sh
chmod +x ./Lunita-Studio-1.7.0-x86_64.AppImage
./Lunita-Studio-1.7.0-x86_64.AppImage
```

Si falta FUSE, añade `--appimage-extract-and-run`. En ambos formatos puedes añadir `--opengl` al comando de inicio si la ventana aparece en negro con Vulkan.

### Si venías de un DEB o RPM

Cierra la aplicación antigua. Abre el nuevo formato y comprueba primero tus historias y copias. Si quieres quitar la versión anterior, desinstala el paquete `lunita-studio` con el gestor de software de tu distribución. Vuelve a anclar la entrada de Lunita y, si es necesario, elígela como aplicación predeterminada para los archivos `.lun`.

### Archivo portátil

Si compilaste o recibiste el archivo `.tar.gz`, extrae la carpeta completa y ejecuta `./Iniciar.sh` desde ella. Este lanzador aplica los mismos ajustes de memoria que AppImage. También puedes ejecutar `./lunita-studio` directamente con la configuración de memoria del sistema.

## Primera sesión

- Para empezar, elige **Nueva historia**, **Abrir historia** o el ejemplo editable *La última marea* (Ctrl+E). También puedes abrir una historia desde la terminal con `flatpak run me.lunita.Studio "$HOME/Documentos/Mi historia.lun"`.
- Usa la barra vertical para cambiar entre **Escribir**, **Fichas**, **Esquema** y **Atlas** (Ctrl+1 a Ctrl+4). Puedes ocultarla en **Preferencias → Barra de vistas**. Las flechas del índice o Ctrl+Mayús+B pliegan el árbol del proyecto.
- En el menú superior **Escribir** puedes elegir una escena, escritura continua (F5), editor dividido (Ctrl+Mayús+D) o concentración (F11). El menú lleva el nombre de la vista actual. Pulsa **Esc** para salir de concentración. F7 muestra el Inspector y F9 abre las instantáneas de la escena.
- Al seleccionar unas palabras puedes darles formato o comentar el pasaje. Esc oculta las herramientas sin soltar la selección. **Aa** permite ajustar la tipografía, el tamaño y el espaciado.
- Pulsa **Ctrl+4** para ver el Atlas de personajes, lugares y tramas. El mapa de escenas permite editar los vínculos. **Ctrl+5** abre el progreso diario, el historial y el temporizador.
- **Ctrl+P** busca títulos y carpetas en la historia. **Ctrl+Mayús+P** busca comandos, por ejemplo *diccionario* o *temporizador*.
- Selecciona una frase y pulsa **Ctrl+Alt+M** para comentarla. Guarda con **Ctrl+Intro**. En **Ctrl+Mayús+M** puedes buscar comentarios, abrir sus pasajes y resolverlos. Para mantener su posición, edita los documentos anotados con Lunita 1.2.0 o posterior.
- Arrastra un PNG o JPEG al manuscrito o usa **Aa → Insertar imagen**. Haz clic en la imagen para ajustar el ancho con **−** y **+** y elegir su alineación. Pulsa el porcentaje para volver al tamaño automático.
- Abre **Aa → Revisar** o pulsa **F3** para revisar la ortografía. Usa **Esta escena** para cambiar a **Todo el manuscrito**. Con las flechas arriba y abajo eliges una sugerencia y con **Intro** la aplicas. **Mayús+F3** vuelve al aviso anterior. **Esc** cierra el panel.
- Haz clic derecho en una palabra subrayada o pulsa **Mayús+F10**. Puedes corregirla, omitir una aparición o guardarla en el diccionario de esta historia. **Conservar repetición** permite mantener un énfasis intencionado durante la revisión.
- En **Ajustes** puedes activar **Autocorregir al escribir**. Al pulsar espacio o Intro, Lunita corrige erratas frecuentes y ofrece **Deshacer** con **Ctrl+Z**. El texto pegado se conserva. La ortografía en español funciona sin conexión mediante Spellbook y RLA-ES. Las sugerencias requieren tu criterio, especialmente en palabras válidas con distintos sentidos.
- **Papelera** conserva los elementos hasta que los restaures o elimines. Puedes leer y copiar el texto de una escena antes de restaurarla. **Vaciar papelera…** pide confirmación e incluye las instantáneas. Si escribiste en la propia carpeta con una versión anterior, elige **Recuperar en Investigación**.
- El menú **Ajustes** reúne el tema oscuro, la escala y la reducción de movimiento. Pulsa **F1** para consultar o cambiar atajos.
- El logotipo de la luna o **Ctrl+Mayús+W** te devuelven a Inicio. Usa la **X de la ventana** o **Ctrl+Q** para salir. Lunita espera a guardar los cambios pendientes. Si el guardado falla, reinténtalo o elige **Guardar una copia** en otra ubicación.

**Importar manuscrito** crea un proyecto nuevo a partir de DOCX, texto UTF-8, RTF o Scrivener. Para Word se convierten el texto, los títulos y los estilos básicos. Los comentarios y el diseño de página se quedan en el original. Para Scrivener, elige el archivo `.scrivx` de la carpeta completa y guarda el `.lun` fuera de ella. Esta conversión es parcial y experimental. Revisa el resultado y conserva los originales con sus adjuntos.

**Exportar manuscrito** (**Ctrl+Mayús+E**) permite preparar un PDF con diseño de página, un DOCX para Word o LibreOffice, un EPUB 3 con índice, HTML, Markdown o texto. El PDF y el EPUB admiten una portada compartida. Puedes indicar tu nombre o seudónimo y ocultar los títulos de trabajo. Revisa el índice antes de guardar. Las notas, comentarios, elementos de Investigación y documentos en la Papelera se quedan en el proyecto.

## Dónde se guardan los datos

**Ctrl+Alt+B** abre las copias de seguridad. Si hubo cambios se crea una copia automática cada 15 minutos y al dejar la historia. Puedes cambiar esta opción o hacer copias manuales. Se conservan diez automáticas por ruta y todas las manuales en `$XDG_DATA_HOME/lunita-studio/copias`. Recuperar crea un archivo nuevo. El proyecto y sus copias contienen información privada sin cifrar. Guarda también una copia en otro dispositivo.

Lunita guarda preferencias y accesos recientes en `$XDG_CONFIG_HOME/lunita-studio` y el ejemplo editable en `$XDG_DATA_HOME/lunita-studio`. Si las variables no están definidas se usan `~/.config` y `~/.local/share`. Tus historias se guardan en la carpeta que elijas.

[Guía con capturas](https://github.com/tuysh/Lunita-Studio/blob/v1.7.0/docs/guia.md) · [Repositorio](https://github.com/tuysh/Lunita-Studio)

## Miniaturas de portada

Lunita genera una miniatura local de la portada al abrir o guardar la historia. La caché de miniaturas puede conservar una imagen fuera del archivo `.lun`, igual que sucede con otros documentos del escritorio. Si no aparece, comprueba que el gestor de archivos tenga activadas las vistas previas para documentos locales y que el proyecto no supere su límite de tamaño.

Flatpak mantiene la caché aislada por defecto. Si quieres que Lunita actualice la caché de miniaturas del escritorio, puedes conceder acceso de lectura y escritura a esa carpeta. El permiso incluye las miniaturas de otros archivos. Cierra Lunita y ejecuta el comando siguiente antes de volver a abrir tu historia.

```sh
flatpak override --user --filesystem=xdg-cache/thumbnails:create me.lunita.Studio
```

La aplicación también incluye un generador Freedesktop para instalaciones con `lunita-studio` en el PATH y el tipo MIME registrado. La orden `lunita-studio --thumbnail historia.lun salida.png 256` lee únicamente el proyecto indicado y crea una miniatura PNG sin abrir el editor. Si el proyecto no tiene portada, no genera la imagen.
