# Arquitectura de Lunita Studio

Lunita usa una arquitectura hexagonal. La lógica de escritura conoce documentos y proyectos. La interfaz y la persistencia dependen de esa lógica y se conectan en el ejecutable.

```mermaid
flowchart LR
    App["lunita-studio"] --> UI["lunita-ui · GPUI"]
    App --> Disk["lunita-storage · SQLite"]
    App --> Es["lunita-proofreading · Spanish"]
    UI --> Cases["lunita-application · Workspace"]
    Cases --> Domain["lunita-domain · Draft y Project"]
    Cases --> Ports["Library y Repository"]
    Cases --> Spell["Speller"]
    Es -. implementa .-> Spell
    Disk -. implementa .-> Ports
    Disk --> Domain
```

| Límite | Código | Responsabilidad |
| --- | --- | --- |
| Dominio | [document.rs](../crates/domain/src/document.rs), [draft.rs](../crates/domain/src/draft.rs), [project.rs](../crates/domain/src/project.rs) | Edición, historial, grafemas, estilo, árbol y recuentos |
| Aplicación | [workspace.rs](../crates/application/src/workspace.rs), [ports.rs](../crates/application/src/ports.rs) | Selección, caché, revisiones y contratos de E/S |
| Entrada | [Desktop](../crates/ui/src/lib.rs), [Studio](../crates/ui/src/studio/mod.rs), [Editor](../crates/ui/src/editor/mod.rs) | Inicio, navegación, comandos, accesibilidad y pintura |
| Salida | [LocalLibrary](../crates/storage/src/library.rs), [FileStore](../crates/storage/src/sqlite.rs) | Archivos, preferencias, conversión y formato [`.lun`](formato-lun.md) |
| Salida | [Spanish](../crates/proofreading/src/lib.rs) | Diccionario en español, sugerencias y autocorrección local |
| Composición | [main.rs](../crates/app/src/main.rs) | Arranque, adaptación al sistema operativo y cierre |

## De una pulsación al archivo

1. GPUI entrega la selección del sistema en UTF-16. El [adaptador de entrada](../crates/ui/src/editor/input.rs) la convierte en índices de caracteres Unicode. Los movimientos normales del cursor respetan grafemas.
2. `Workspace::edit` modifica un `Draft`. El texto usa un árbol de fragmentos de Ropey. La edición recalcula los inicios de palabra del tramo sustituido y su borde derecho. Los cambios de selección por sí solos no ensucian el archivo.
3. El editor calcula las líneas del área visible y un margen. Divide los párrafos muy largos en segmentos de presentación de unos 1536 caracteres, ajustando el corte al grafema. No añade saltos al texto. El desplazamiento conserva un ancla de caracteres y un desplazamiento visual.
4. La [política de autoguardado](../crates/application/src/autosave.rs) programa un guardado tras 500 ms de pausa o 10 segundos desde la primera edición pendiente. Se usa un único temporizador por intervalo y se cancela al empezar a guardar. Perder el foco de ventana o pulsar Ctrl+S también solicita el guardado. `begin_save` produce un lote de cambios y su revisión. Los documentos del lote comparten las partes inalteradas del árbol de texto con el editor. El proceso puede seguir escribiendo.
5. Una cola de ocho solicitudes por proyecto ejecuta el trabajo en orden. GPUI asigna un hilo al proyecto para que SQLite reutilice la memoria entre operaciones de archivos grandes. Al soltarse el último emisor, se vacía la cola y se liberan la conexión y el hilo. El adaptador de disco escribe los nodos y cuerpos modificados, las bajas y las instantáneas en una transacción. Hay un único guardado en curso por proyecto. Para textos e instantáneas de al menos 256 KiB se reserva la columna de texto y se escriben los fragmentos de Ropey con un búfer de 64 KiB dentro de esa transacción.
6. `finish_save` confirma únicamente la revisión enviada. Las ediciones posteriores quedan pendientes. Un fallo conserva el lote en memoria para reintentar o guardar una copia. El cierre y el regreso a Inicio esperan la última revisión, incluso si el autor siguió escribiendo durante el primer guardado.

Al rescatar un archivo, el adaptador SQLite copia por bloques a un archivo temporal y aplica las ediciones pendientes antes de publicarlo. Si una escritura externa impide leer el original, devuelve el control al terminar la espera de SQLite. El aviso de error de la copia es independiente del estado del guardado del original.

### Copias de seguridad

`BackupSchedule` compara revisiones confirmadas y tiempo monotónico. El primer guardado con cambios arma un único temporizador. Mientras no haya novedades, el editor no despierta para consultar el disco. La copia pasa por la misma cola que el guardado y se identifica con su revisión. Al salir se vuelve a consultar la revisión para cubrir las ediciones que hayan llegado mientras se archivaba el proyecto.

El adaptador de almacenamiento obtiene una imagen SQLite cerrada, crea un ZIP temporal, lo publica y después retira las copias automáticas antiguas de la misma ruta. Si falla la última copia, la aplicación conserva el original guardado, avisa y permite un segundo intento de salida. Los fallos del guardado del propio proyecto mantienen la protección contra el cierre.

## Página de escritura y navegación

El [cálculo de paneles](../crates/ui/src/studio/panels.rs) decide primero si caben el índice, el texto y el Inspector. Vuelve a calcularlo con los 4,25 rem de la barra de vistas y solo reserva ese ancho si se mantienen los paneles elegidos. La barra se oculta en concentración y en ventanas de menos de 53 rem de ancho o 26 rem de alto. Estos ajustes de espacio no modifican la preferencia guardada.

En la Papelera, la barra conserva su posición sin marcar ninguna vista como activa. Al elegir una vista desde la barra, los atajos o la paleta de comandos, Lunita usa el mismo destino que «Volver al proyecto» y abre la vista solicitada. Desde una vista previa, **Esc** sigue volviendo primero a la lista.

Las [herramientas de selección](../crates/ui/src/editor/selection_bar.rs) usan los rectángulos que ya calcula el editor para las líneas visibles. Se colocan dentro del panel activo, fuera del fragmento seleccionado, con preferencia por un hueco entre párrafos. Durante un arrastre, la composición de texto del sistema o la lectura de una referencia bloqueada permanecen ocultas. Las acciones conservan el foco del editor. [Las pruebas de página](../crates/app/tests/suite/page.rs) verifican el formato, el efecto de Esc y la navegación con y sin la barra de vistas.

La [bienvenida](../crates/ui/src/home.rs) elige la resolución de la ilustración según el tamaño real que ocupará en pantalla. Al abrir una historia se libera la imagen. La lista de recientes se dibuja sin decodificarla. Los fundidos de entrada duran 230 ms en Inicio y 145 ms al cambiar de vista. Se omiten cuando el usuario activa **Reducir movimiento**.

## Lectura y memoria

Al abrir un archivo se leen la estructura del árbol, los metadatos, las notas y sinopsis y el cuerpo activo. La carga de otro cuerpo se identifica por documento y turno de selección. Una respuesta tardía nunca sustituye al documento actual. En el panel de referencia solo se admite para su propio identificador.

[Fichas](../crates/ui/src/studio/plan/cards.rs) genera filas con encabezados para grupos consecutivos del mismo padre y conserva el orden de lectura. El tablero dibuja las filas visibles y un margen. [Esquema](../crates/ui/src/studio/plan/outline.rs) mantiene su propio conjunto de carpetas plegadas. Las filas se reutilizan mientras se conserven la revisión estructural, la raíz, el modo y los pliegues. El ancho disponible decide cuántas fichas entran en una fila.

El Inspector se actualiza con los metadatos de la selección. Cuando falta el texto, se aplaza la petición del cuerpo hasta que se necesita, por ejemplo al editar, dividir la vista o capturar una instantánea. Una selección posterior sustituye la petición pendiente. Al abrir el archivo, el adaptador SQLite lee los recuentos de versiones por documento usando el índice. La sesión actualiza el contador al confirmar el lote de guardado. Consultar el historial de una escena carga la lista de versiones. El texto de una instantánea se lee al compararla. Cada versión conserva su propia posición al cambiar el ancho de la ventana. Las fechas guardadas como instantes absolutos se presentan según el calendario local.

El [buscador](../crates/ui/src/studio/finder.rs) espera 120 ms tras la última pulsación y compila la [consulta](../crates/domain/src/find.rs) fuera de la interfaz. La búsqueda literal predeterminada recorre los caracteres de la cuerda de Ropey con KMP. Las opciones avanzadas comparten una expresión compilada y, para una escena, usan una copia UTF-8 del texto original. El puerto `Repository::search_query` recorre un documento por vez y superpone los cambios pendientes de la sesión sin exigir un guardado. Los resultados de proyecto son de solo lectura.

Para [reemplazar](../crates/domain/src/document/replacements.rs), el dominio cuenta las coincidencias y guarda las posiciones de hasta 500. El reemplazo individual actualiza las posiciones restantes y completa esa lista desde el tramo aún sin visitar. El reemplazo en lote recorre también ese tramo y construye una nueva cuerda con las marcas de estilo en segundo plano. El editor valida la escena, el texto, los estilos y el bloqueo del panel antes de aplicar el resultado como una sola edición. El diálogo conserva el estado de la última operación para deshacerla si la revisión sigue vigente.

El [comparador de texto](../crates/domain/src/document/changes.rs) recorre los dos documentos de Ropey desde los extremos y excluye el prefijo y el sufijo comunes sin dividir la palabra editada. Compara los segmentos Unicode del tramo restante con el algoritmo de Myers y devuelve intervalos en caracteres. La [vista de comparación](../crates/ui/src/editor/preview.rs) ejecuta el cálculo en segundo plano y busca por posición solo las marcas visibles. Las marcas de revisión son temporales y no se añaden al formato de la escena.

Para limitar la memoria, al superar 65 536 caracteres o 24 576 segmentos por lado dentro del tramo revisado, se marca el bloque. Las inserciones y eliminaciones puras se localizan directamente. La búsqueda de diferencias por palabra recibe un presupuesto de 80 ms. Si lo agota, se permite agrupar cambios. El indicador de palabras siempre usa los dos recuentos completos.

Al entrar en Inicio se consulta la fecha de modificación de hasta ocho archivos mediante el puerto `Library::modified`. La consulta se ejecuta en segundo plano, sin abrir las bases de datos ni adquirir sus bloqueos. El identificador de visita descarta las respuestas de una pantalla anterior. La hora de apertura o de lectura del archivo no se usa como fecha de edición.

El presupuesto actual de caché es de **8 MiB estimados o 64 documentos**. Se expulsan primero los borradores limpios menos recientes. La selección actual, las escenas visibles y las ediciones pendientes están protegidas y pueden exceder el presupuesto. Este presupuesto se aplica exclusivamente a la caché de borradores. El proceso completo incluye también la ventana, los tipos de letra, las bibliotecas y el controlador gráfico. Consulta [las mediciones de Linux](mediciones.md).

El historial de edición se conserva mientras el borrador permanece en la caché. Se limita a 200 pasos y unos 8 MiB por borrador, con al menos el último paso, aunque sea un pegado mayor. Las instantáneas nombradas sí se conservan al cerrar el archivo.

En modo dividido los paneles usan el mismo documento y mantienen selecciones independientes. Los cambios de longitud remapean las posiciones del otro panel. En escritura continua se colocan escenas contiguas en el mismo lienzo. Cada escena mantiene su identidad y su propio historial.

## Revisión ortográfica

- La aplicación define el puerto `Speller`. [Spanish](../crates/proofreading/src/lib.rs) incorpora Spellbook y el [léxico panhispánico RLA-ES](../crates/proofreading/assets/ORIGEN.md). El ejecutable pasa una única instancia compartida a los editores. La primera consulta de ortografía construye el diccionario fuera del hilo de interfaz. La autocorrección al escribir consulta una tabla pequeña de sustituciones comprobadas por las pruebas del adaptador.
- [Proofreader](../crates/application/src/proofreading.rs) opera sobre una versión inmutable de una escena. Lee bloques de 8 192 caracteres con hasta 256 de contexto en cada extremo. El bloque que contiene el comienzo de cada palabra es responsable de ella. La normalización Unicode se aplica a la consulta y las posiciones siguen refiriéndose al original.
- El [subrayado](../crates/ui/src/editor/spelling.rs) espera 220 ms de pausa y se limita a las zonas visibles. Sus marcas son efímeras. Un cambio descarta el trabajo anterior y desplaza los avisos intactos. Las respuestas tardías se validan contra el documento, la revisión del texto y el vocabulario antes de pintar o aplicar un cambio.
- La [ruta de revisión](../crates/application/src/review.rs) contiene identificadores e intervalos en orden de lectura. El [panel](../crates/ui/src/studio/proofreading/scan.rs) consulta primero los borradores abiertos, incluidos los cambios pendientes. Solicita una escena a la vez al repositorio, se detiene al encontrar un aviso y reutiliza el texto para abrirla. Al cancelar se comprueba una señal entre bloques. Un error de lectura ofrece reintentar.
- `Draft::correct` comprueba el fragmento esperado, conserva el formato y añade un paso propio al historial. Mientras el panel está abierto, el último borrador corregido queda protegido de la expulsión de caché para permitir deshacer desde otra escena.
- [Vocabulary](../crates/domain/src/vocabulary.rs) conserva los nombres aprendidos en el proyecto. Las omisiones de sesión viven en `Workspace` y se ajustan al editar. Las preferencias de subrayado y autocorrección pertenecen al dispositivo.

## Estructura y recuentos

- El dominio calcula los totales de cada carpeta en un recorrido de abajo arriba. Las palabras incluyen su texto propio y el de sus descendientes. Una meta explícita sustituye la suma de objetivos internos en ese nivel y cubre todo el subárbol. En ausencia de una meta propia, el recorrido suma también las palabras y las escenas realmente cubiertas por objetivos. Así, una escena vacía sin meta o un texto de carpeta sin cubrir dejan la suma marcada como parcial. La pertenencia a la compilación se evalúa al exportar.
- `Workspace::section` conserva los totales hasta que cambia el número de palabras, una meta o la estructura. `Workspace::scene_number` enumera los documentos de texto del manuscrito en orden de lectura. Su índice solo se reconstruye si cambia el árbol. Plegar una parte o modificar una nota conserva ambos cálculos.
- La interfaz calcula el espacio para la ilustración con el número de filas desplegadas del árbol y el alto disponible. El desplazamiento de la lista no cambia ese espacio. El formato de millares se aplica al presentar las cifras y el diálogo de metas admite los espacios de agrupación.

### Comentarios sobre pasajes

`Draft` mantiene las posiciones de los comentarios en caracteres y comparte el texto de las notas con su historial. Deshacer solo restaura los vínculos de las notas que siguen existiendo. Un cambio de estado o una eliminación manual se mantiene. En reemplazos masivos se proyectan los dos extremos de cada intervalo durante el recorrido del texto, sin crear un registro por coincidencia. La interfaz combina marcas solapadas en el área visible y recorre las notas del proyecto sin cargar los cuerpos de otras escenas. Los exportadores reciben exclusivamente los textos y los estilos destinados a publicación.

### Progreso de escritura

`Workspace::edit_on` calcula la diferencia entre recuentos incrementales de la misma escena de manuscrito, incluidos deshacer y rehacer. Solo consulta el día local si varía el número de palabras. No atribuye el texto de una escena a una fecha nueva cuando cambia de carpeta. [Progress](../crates/domain/src/progress.rs) conserva el saldo por día y [Sprint](../crates/application/src/sprint.rs) gestiona las pausas con un reloj monotónico. El adaptador gráfico mantiene una tarea mientras la sesión está en curso y actualiza el reloj visible una vez por segundo.

### Atlas

[Atlas](../crates/domain/src/atlas.rs) mantiene los enlaces entre documentos de Investigación y escenas mediante identificadores estables. Un índice inverso permite mostrar los perfiles de una escena en el Inspector y calcular qué perfiles aparecen juntos sin consultar el texto de la novela. La selección de Atlas es independiente del cursor de escritura. El directorio, el mapa y los selectores solo dibujan las filas visibles. El guardado incluye los perfiles modificados en la misma transacción que los nodos.

## Incorporar funciones

- Una nueva operación de edición empieza por una prueba de dominio. Si afecta a varios documentos, las reglas de coordinación pertenecen a `Workspace`.
- Un nuevo almacén implementa los puertos de aplicación. Los detalles de SQLite, XML y RTF quedan en el adaptador.
- Las vistas usan los mismos identificadores del árbol. Evita guardar índices visuales como identidad o cargar todos los cuerpos al construir otra vista.
- [Edition](../crates/application/src/edition.rs) selecciona la prosa y los encabezados del manuscrito. La vista previa y los seis formatos recorren el mismo esquema. [El adaptador de salida](../crates/storage/src/output.rs) lee una escena cada vez, escribe el archivo temporal y publica el destino tras cerrar el contenedor. El PDF utiliza Pango para componer párrafos y Cairo para paginarlos con fuentes incrustadas. La muestra reutiliza el mismo compositor con texto de ejemplo. El adaptador valida las reglas de estilo y convierte el HTML inicial a un conjunto cerrado de marcas tipográficas. La imagen de portada se almacena dentro del proyecto y también se incluye en el EPUB.

### Portapapeles de X11

La lectura normal de GPUI conserva las marcas de formato entre documentos de Lunita. Si falla al pegar en el editor en X11, el [adaptador de texto](../crates/ui/src/editor/clipboard/x11.rs) abre una conexión temporal, solicita UTF-8 y espera hasta 750 ms para el reintento completo. La espera utiliza el descriptor de X11. Al recibir una transferencia incremental, solo entrega el texto al editor cuando llega el bloque final vacío y la secuencia UTF-8 está completa. Las pulsaciones posteriores conservan su orden. Si no se obtiene texto, la selección y el historial quedan intactos. Wayland mantiene la ruta nativa.

## Verificación

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --features driver --locked -- -D warnings
cargo test --workspace --locked
```

En `app`, `domain` y `storage` se compila un ejecutable de integración por paquete. Para añadir un módulo a la batería, decláralo en `tests/suite/main.rs`. Cargo también descubre los archivos independientes que se añadan directamente a `tests/`. Para ejecutar solo las pruebas de página usa `cargo test --locked -p lunita-studio --test suite page::`.

Las [pruebas de escritorio](../crates/app/tests/suite/desktop.rs) ejecutan el adaptador GPUI y el repositorio real con archivos temporales. Los ensayos del [núcleo](../crates/domain/examples/latency.rs) y de [la ventana bajo X11](../scripts/measure_linux.py) separan el coste de edición del de presentación.
