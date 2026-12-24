# Proyectos .lun

Un proyecto de Lunita Studio es un archivo SQLite. La extensión es `.lun`. Se puede trasladar con el editor cerrado. Conserva copias de seguridad fuera del equipo, sobre todo durante esta etapa inicial.

## Identificación

| Campo del encabezado de SQLite | Valor |
| --- | --- |
| `application_id` en el byte 68 | `0x4c554e53` (ASCII `LUNS`) |
| `user_version` | `1` o `2` |
| Tipo MIME en Linux | `application/x-lunita-studio` |

El [esquema SQL](../crates/storage/src/schema.sql) y la [codificación de campos](../crates/storage/src/wire.rs) son las referencias de esta versión. La apertura verifica la firma, la codificación UTF-8 de la base y la versión antes de leer el contenido. Una versión posterior se rechaza.

## Contenido

- `project` contiene una sola fila con título, meta en palabras, siguiente identificador y nodo activo del último guardado.
- `nodes` almacena los metadatos en JSON. Los identificadores son locales al proyecto y no se vuelven a utilizar. Las carpetas de sistema son Manuscrito (1), Investigación (2) y Papelera (3). El orden de cada lista `children` determina el recorrido de sus descendientes. Cada nodo tiene un único padre salvo esas tres raíces. La profundidad máxima es de 64 niveles.
- `bodies` contiene un texto UTF-8 y una lista JSON de marcas por nodo. Una carpeta también puede contener texto.
- `versions` guarda instantáneas completas con nombre, referencia al nodo, palabras y fecha en segundos Unix. La restauración crea una instantánea del texto desplazado dentro de la misma transacción.

Las marcas son ternas `[inicio, fin, bits]` ordenadas y sin solapamientos. Se cuentan caracteres Unicode escalares desde cero con el extremo final excluido. Por ejemplo, en «A🌙B» la marca `[1,2,3]` aplica negrita y cursiva a la luna. El estilo normal se omite.

| Marca | Bit |
| --- | ---: |
| Negrita | 1 |
| Cursiva | 2 |
| Subrayado | 4 |
| Tachado | 8 |
| Resaltado | 16 |

Los metadatos indican si el nodo es carpeta, su título, sinopsis, notas, etiqueta y estado (0 idea, 1 borrador, 2 en revisión, 3 finalizado). Incluyen su meta, la opción de compilar, los recuentos y la ubicación anterior cuando se mueve a la papelera.

## Ilustraciones

El primer guardado de un cuerpo o una instantánea con imágenes crea [tres tablas](../crates/storage/src/sqlite/illustrations.rs) y cambia `user_version` a 2 en la misma transacción. Los editores que solo conocen la versión 1 rechazan estos archivos para proteger la posición de cada ilustración. La versión se mantiene aunque se eliminen todas las imágenes.

- `pictures(key, data)` guarda una copia de cada PNG o JPEG procesado, identificada por el SHA-256 de sus bytes.
- `body_pictures(owner, pos, key, width_percent, alignment)` enlaza el identificador del nodo con la imagen. `pos` es el desplazamiento Unicode del carácter de sustitución de objeto U+FFFC. Un U+FFFC literal sin vínculo se trata como texto.
- `version_pictures(owner, pos, key, width_percent, alignment)` utiliza el identificador de la instantánea. El guardado elimina los binarios que ya no aparecen en ningún documento ni instantánea.

Cada aparición tiene su propio formato. En ambas tablas, `width_percent` indica un porcentaje del ancho del texto entre 1 y 100 o `NULL` para el tamaño automático. La altura se calcula a partir de las proporciones originales. La columna `alignment` vale −1 para la izquierda, 0 para el centro y 1 para la derecha. Los archivos iniciales del formato 2 sin estas columnas se leen con tamaño automático y alineación centrada. Las columnas se añaden al guardar imágenes en la tabla correspondiente.

La [importación de imágenes](../crates/storage/src/pictures.rs) valida el contenido y las dimensiones. Descarta metadatos, perfiles de color y miniaturas. Conserva los datos comprimidos del JPEG cuando sus píxeles decodificados coinciden tras la limpieza y la orientación es normal. En los demás casos aplica la orientación y genera un PNG sin pérdida. Las imágenes con perfiles de color especiales pueden verse distintas tras retirar el perfil. El proyecto guarda el contenido procesado sin la ruta ni el nombre de origen.

## Diseño del libro

La tabla opcional `book_design(id, pages, cover)` se crea al guardar un diseño y contiene una fila con `id = 1`. El campo `pages` guarda los ajustes de PDF en JSON, incluidos el CSS y el texto inicial en HTML. El campo `cover` guarda un JPEG sin metadatos de la foto, con un máximo de 3000 píxeles por lado, o `NULL` si la historia no lleva portada. La ruta de origen, el destino de compilación y el campo de autoría quedan fuera de esta tabla.

Guardar una portada mantiene la versión de formato del proyecto. Una historia sin diseño usa los valores de Novela y se abre sin migración. Las copias de la historia incluyen el diseño. Quien reciba el `.lun` tendrá acceso al contenido de los campos avanzados.

## Comentarios

La tabla opcional `comments(item, id, first, last, excerpt, note, resolved)` se crea al guardar comentarios. El identificador es local al documento. Los límites del fragmento forman un intervalo semiabierto en valores escalares Unicode, como las marcas de formato. Ambos son nulos cuando el comentario queda sin vínculo. La cita conserva hasta 180 caracteres de la selección original. Cada nota admite hasta 16 384 caracteres.

El guardado escribe cuerpo y comentarios en la misma transacción. Si una versión anterior a la 1.2.0 reescribe el cuerpo, dos disparadores de SQLite cubren las operaciones de inserción y actualización para dejar las notas sin vínculo en ese documento. Así se conservan las citas sin señalar pasajes incorrectos. Para mantener los vínculos, edita esos archivos con la versión 1.2.0 o posterior.

## Progreso de escritura

`writing_goal` conserva la meta diaria en palabras. `writing_days` guarda el saldo neto del manuscrito por fecha local en formato `AAAA-MM-DD`. Solo se conservan fechas con cambios netos distintos de cero. El guardado utiliza totales absolutos por fecha para que un reintento no duplique el trabajo. No se guardan pulsaciones, horas de conexión ni duraciones de sesiones. La compilación excluye este historial.

## Atlas de la historia

Las tablas opcionales `atlas(item, category)` y `atlas_scenes(profile, scene)` guardan la categoría de cada texto de Investigación y los vínculos que haya elegido el autor. El identificador es el del documento. El título, la etiqueta, la sinopsis, las notas, la prosa y las instantáneas se comparten con Investigación. Los valores de categoría son 0 (personaje), 1 (lugar) y 2 (trama).

Mover una escena o un perfil a la papelera oculta sus vínculos hasta la restauración. La eliminación definitiva borra los vínculos correspondientes mediante claves foráneas. Para trasladar un perfil al manuscrito, primero hay que quitarlo del Atlas. Los archivos anteriores se abren sin crear estas tablas.

## Diccionario de la historia

Desde 1.2.0, la tabla opcional `vocabulary(word TEXT PRIMARY KEY)` guarda hasta 10 000 palabras de 64 letras cada una. Se conserva la grafía en Unicode NFC. La búsqueda de duplicados distingue los acentos y admite diferencias de mayúsculas. [El adaptador SQLite](../crates/storage/src/sqlite.rs) crea la tabla al guardar el primer cambio del diccionario. Un archivo sin esta tabla abre con un vocabulario vacío, con la misma versión de formato.

**Guardar una copia** incluye el vocabulario, también si hay cambios pendientes. Las omisiones temporales, los subrayados de ortografía y las sugerencias quedan fuera del archivo y del texto exportado.

## Papelera y recuperación

Desde la versión 1.1.1, la interfaz muestra la raíz 3 como lista y protege la edición de todos sus descendientes. Los elementos conservan su cuerpo, metadatos y versiones hasta que se confirme su eliminación. Vaciar la papelera quita los descendientes en una transacción. El nodo 3 se conserva. No hay caducidad.

Los proyectos anteriores pueden tener texto o instantáneas en la propia raíz 3. **Recuperar en Investigación** crea un texto en la raíz 2, mueve allí el contenido y los metadatos y reasigna las instantáneas sin cambiar sus fechas. Abrir el proyecto no inicia una migración.

## Guardado y privacidad

Lunita solicita un bloqueo exclusivo del archivo al abrirlo. Usa transacciones, sincronización completa y un diario temporal de SQLite. Si ves un archivo `-journal` después de una interrupción, consérvalo junto al proyecto para permitir su recuperación. La opción **Guardar una copia** incluye los cambios pendientes y nunca reemplaza un destino existente.

El formato no está cifrado. El bloqueo es cooperativo y el almacenamiento está pensado para discos locales. No se ha validado la edición simultánea en directorios sincronizados ni sistemas de red. Los datos de papelera pueden recuperarse desde la aplicación hasta su eliminación definitiva. Esta operación tampoco equivale a un borrado seguro del soporte.

Las preferencias y la posición de lectura se guardan por separado en `$XDG_CONFIG_HOME/lunita-studio/preferencias.json`, con `~/.config` como directorio predeterminado. La lista de ocho recientes incluye rutas, títulos, recuentos, selección y carpetas desplegadas. Quitar una entrada de la lista conserva el archivo. El ejemplo editable vive en `$XDG_DATA_HOME/lunita-studio`, habitualmente en `~/.local/share/lunita-studio`.

### Archivo local de copias

En `$XDG_DATA_HOME/lunita-studio/copias` se guarda un ZIP por copia. Cada ZIP contiene `historia.lun` y `lunita.json` con identificador, origen, título, fecha, tamaño, palabras y tipo de copia. Los archivos se crean con permisos privados. Carecen de cifrado y pueden conservar documentos eliminados posteriormente del original. Para llevar una copia a otro equipo puedes extraer `historia.lun` en una carpeta nueva y abrirla con Lunita.

**Recuperar y abrir** comprueba los tamaños, el CRC del ZIP, la coherencia de SQLite, el árbol, el título y el recuento antes de publicar un archivo nuevo. La aplicación admite archivos de hasta 16 GiB en esta función. Deja espacio para la base temporal y la copia comprimida. Se conservan diez automáticas por ruta y todas las manuales. Cambiar el nombre del original inicia un historial en la nueva ruta. El anterior seguirá accesible desde Inicio.

## Importar una historia

En Inicio elige **Importar manuscrito**. Selecciona el original e indica un destino nuevo. Guarda y cierra el proyecto de origen en su programa antes de convertirlo. En archivos grandes, deja que termine la importación y revisa el texto resultante antes de empezar a editar.

| Origen | Se convierte | Límites actuales |
| --- | --- | --- |
| DOCX de Word y LibreOffice | Texto visible, títulos jerárquicos, énfasis, subrayado, tachado, resaltado, tabuladores, saltos y texto de tablas | Las tablas pasan a párrafos. No se trasladan objetos, maquetación, numeración automática, comentarios, encabezados de página ni notas al pie. Se importa la versión con las inserciones aceptadas y los borrados descartados. |
| TXT en UTF-8 | Un documento de texto. Normaliza saltos de línea. | Sin formato |
| RTF | Texto, estilos básicos y caracteres Unicode | Sin tipografías ni maquetación originales. Los campos y recursos incrustados se omiten o se representan mediante un marcador. |
| Scrivener 2 o 3, `.scrivx` | Orden, estructura, texto RTF, sinopsis, notas, metas en palabras, etiquetas y estados aproximados | Importación parcial y experimental. Sin imágenes, PDF, instantáneas, comentarios ni ajustes de compilación. Probada con datos sintéticos. |

Para **DOCX** se leen `word/document.xml` y, si está disponible, `word/styles.xml` en UTF-8. Lunita reconoce títulos de nivel 1 a 9, incluidos estilos basados en esos niveles. Un título con subtítulos subordinados forma una carpeta. Los demás se convierten en escenas. Si hay una portada de texto con estilos *Título* y *Subtítulo*, el primero da nombre a la historia y el segundo queda en las notas de Manuscrito. Sin títulos se crea una escena. Los enlaces se importan como texto visible.

El [lector de DOCX](../crates/storage/src/docx.rs) admite archivos de hasta 512 MiB, 16 384 entradas, 64 MiB de XML de documento, 4 MiB de estilos y 20 000 encabezados. Rechaza XML con DTD y archivos protegidos por contraseña. Lee las partes en memoria sin extraer el archivo al disco ni abrir recursos externos. El aviso final informa de los objetos y referencias encontrados en los párrafos. Revisa el resultado con el original a mano.

Para Scrivener selecciona el archivo `.scrivx` dentro del proyecto descomprimido. Hace falta la carpeta `Files` contigua. También puedes pegar la ruta de una carpeta `.scriv` con un solo `.scrivx`. Guarda el nuevo archivo fuera de ella. El lector admite las variantes de XML 1.0 con identificadores numéricos y 2.0 con UUID. Si falta el RTF de un elemento, se considera vacío. Comprueba que el original esté disponible por completo en el disco.

El importador procesa un cuerpo por vez. Admite un manifiesto de hasta 24 MiB y un millón de nodos XML, cada RTF principal de hasta 64 MiB y cada archivo de notas o sinopsis de hasta 4 MiB. Interrumpe la conversión si encuentra un documento ilegible. Consulta las [pruebas de importación](../crates/storage/tests/suite/scrivener.rs) para ver los casos cubiertos.
