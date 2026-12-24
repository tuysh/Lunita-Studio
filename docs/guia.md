# Una primera sesión con Lunita Studio

Abre **La última marea** desde Inicio o pulsa **Ctrl+E**. Si ya tienes proyectos recientes, elige **Abrir ejemplo** junto a la lista. El ejemplo se guarda en tu equipo y conserva tus cambios. Puedes probar el flujo completo sin abrir tu propio manuscrito.

Si instalaste **Flatpak**, guarda tus historias en **Documentos**. Si prefieres otra ubicación, puedes [dar acceso a la carpeta de tus manuscritos](../packaging/linux/LEEME.md#flatpak). Lunita necesita escribir junto al archivo `.lun` para proteger tus cambios mientras guarda.

[Traer mi historia de Scrivener](#si-vienes-de-scrivener) · [Revisar en español](#ortografía-y-autocorrección) · [Comentar](#comenta-un-fragmento) · [Exportar](#comparte-tu-manuscrito) · [Recuperar una copia](#recupera-una-historia-completa)

## Encuentra tu espacio de escritura

En la barra vertical izquierda puedes pasar de **Escribir** a **Fichas**, **Esquema** y **Atlas**. El cambio conserva la escena activa. Si prefieres trabajar sin esa barra, abre [**Ajustes**](#personaliza-lunita) con el engranaje de abajo y desactiva **Barra de vistas** en **Apariencia**. El engranaje queda al pie del índice o, si también lo pliegas, en la parte superior. Cuando la ventana es pequeña la barra se oculta automáticamente para que quepan los paneles. El menú superior y los atajos **Ctrl+1** a **Ctrl+4** siguen disponibles.

La doble flecha junto al título de la historia o **Ctrl+Mayús+B** oculta el índice. **F7** abre o cierra el [Inspector](img/inspector.png). Allí encontrarás la sinopsis, las notas, los comentarios y la meta del documento activo. Si la ventana es muy estrecha, abre el panel que necesites y vuelve al manuscrito al terminar. Al actualizar, Lunita respeta la disposición y la tipografía que habías guardado.

Selecciona unas palabras para ver las acciones de **negrita**, *cursiva*, subrayado y comentario. Pulsa **Esc** para seguir leyendo sin perder la selección. El menú **Aa** también permite tachar y resaltar texto, ajustar la letra y el interlineado o abrir la revisión ortográfica.

![Formato, tamaño de letra, espaciado y revisión en el menú Aa](img/formato.png)

## Inserta una imagen en el manuscrito

Coloca el cursor donde quieras la ilustración. Abre **Aa** y pulsa el icono de imagen, o haz clic derecho y elige **Insertar imagen…**. También puedes arrastrar un archivo al texto. Lunita admite un PNG estático o un JPEG por vez, de hasta 24 MiB, 24 megapíxeles y 12 000 píxeles por lado.

La imagen aparece centrada entre párrafos. Haz clic en ella para ver sus controles.

- Pulsa **−** o **+** para cambiar el ancho en pasos de cinco puntos porcentuales. El porcentaje se refiere al ancho del texto. La altura se ajusta para conservar las proporciones. Pulsa el porcentaje para volver al tamaño **Auto**.
- Usa los tres botones de alineación para colocarla a la **izquierda**, en el **centro** o a la **derecha**.
- Con el botón derecho puedes elegir directamente el 25 %, 50 %, 75 % o 100 % del ancho. Si repites una ilustración, puedes ajustar cada copia por separado.

![Ilustración alineada a la derecha al 31 % del ancho del texto](img/ilustracion.png)

Puedes deshacer cada ajuste con **Ctrl+Z**. Con la imagen seleccionada, puedes borrarla con **Supr**, moverla con **Ctrl+X** y **Ctrl+V** o deshacer la inserción con **Ctrl+Z**. Si cambias de escena o mueves el cursor mientras se procesa, vuelve a insertarla en el lugar elegido.

Lunita procesa el archivo en tu equipo, aplica la orientación y elimina los metadatos, incluida la ubicación GPS. Conserva la resolución y la transparencia. El tamaño de la copia sin pérdida puede aumentar, sobre todo al girar una foto. El archivo original queda intacto.

**Compatibilidad.** El primer guardado con ilustraciones actualiza el [formato del proyecto](formato-lun.md#ilustraciones) a la versión 2. Si necesitas seguir abriendo la historia con una edición anterior de Lunita, usa **Guardar una copia** antes de insertar la primera imagen.

Al exportar, PDF, Word, EPUB y HTML respetan el ancho y la alineación de las ilustraciones dentro del espacio disponible. Markdown usa enlaces de datos y, para las imágenes con ajustes personalizados, etiquetas HTML. Algunos lectores bloquean estos elementos. El texto plano marca cada posición con `[Imagen]`.

## Personaliza Lunita

Con una historia abierta, pulsa el engranaje de **Ajustes** o usa **Ctrl + coma**. Elige una sección a la izquierda. Si la ventana es estrecha, pulsa el nombre de la sección en la parte superior para cambiar de una a otra.

![Ventana de Ajustes con la sección Apariencia y sus interruptores](img/ajustes.png)

- En **Apariencia** puedes activar el tema oscuro, mostrar la barra de vistas, reducir las animaciones y ampliar la interfaz hasta el 200 %.
- En **Escritura** prueba la tipografía, el tamaño de letra y el interlineado en las dos líneas de muestra. Estos ajustes cambian cómo ves el texto en el editor. El [diseño de la exportación](#portada-y-páginas) se elige por separado.
- En **Ortografía** puedes activar el subrayado y la autocorrección por separado, revisar tu texto o consultar el diccionario de la historia.
- En **Copias de seguridad** decide si quieres copias automáticas y consulta las que ya tienes. Aunque desactives las copias, Lunita sigue guardando tus cambios en el archivo de la historia.
- En **Atajos** personaliza las teclas o abre **Acceso rápido** para buscar una acción por su nombre.

Las preferencias se guardan al cambiarlas y se aplican a todas tus historias en este equipo. Pulsa **Listo** o **Esc** para volver al manuscrito.

## Si vienes de Scrivener

Puedes empezar con el ejemplo para probar los atajos y luego traer tu historia. Las funciones que más usarás están en estos lugares.

| En Scrivener | En Lunita |
| --- | --- |
| Binder | Pulsa **F6** para pasar al índice del proyecto o **Ctrl+Mayús+B** para mostrarlo. |
| Draft y Research | **Manuscrito** e **Investigación**. Solo exportas el material elegido del manuscrito. |
| Corkboard y Outliner | [**Fichas** y **Esquema**](#cambia-el-orden-de-dos-escenas) con **Ctrl+2** y **Ctrl+3**. Vuelve a escribir con **Ctrl+1**. |
| Scrivenings | [**Escritura continua**](#lee-una-transición-y-escribe-sin-distracciones) con **F5**. |
| Inspector y Snapshots | **F7** para el Inspector y **F9** para [las instantáneas de la escena](#ensaya-un-final-distinto). |
| Split editor | [**Editor dividido**](#consulta-una-referencia-mientras-escribes) con **Ctrl+Mayús+D**. Cambia de panel con **F8**. |
| Compile | [**Exportar manuscrito**](#comparte-tu-manuscrito) con **Ctrl+Mayús+E**. |

**Para traer un proyecto de Scrivener 2 o 3**

1. Espera a que termine la sincronización del proyecto original y ciérralo. Si lo tienes en un ZIP, descomprímelo. Comprueba que la carpeta `.scriv` contiene tanto el archivo `.scrivx` como la carpeta `Files`.
2. Elige **Importar manuscrito** en Inicio o pulsa **Ctrl+Mayús+O**. En **Original** elige el archivo `.scrivx`. Elige un nombre de archivo `.lun` nuevo fuera de la carpeta original.
3. Lee el informe de importación. Comprueba las escenas vacías, sobre todo si había archivos pendientes de descargar. Un documento sin su archivo RTF puede aparecer en el índice sin texto.
4. Recorre las partes con **Ctrl+3**. Compara una escena del principio, una del medio y una del final con el original. Comprueba las cursivas, las sinopsis y las notas. En **Ctrl+Mayús+E** revisa qué secciones se incluirán al exportar.

La conversión es **parcial y experimental**. Conserva el original para consultar adjuntos, instantáneas, comentarios y ajustes de exportación. Algunos estados se aproximan a los disponibles en Lunita. Una vez que hayas comprobado la importación, usa **Ctrl+Alt+B → Crear copia** para conservar ese punto de partida. Consulta los [formatos admitidos y sus límites](formato-lun.md#importar-una-historia).

## Encuentra acciones y documentos

**Ctrl+Mayús+P** abre **Acceso rápido**. Puedes buscar por lo que quieres hacer. Prueba con *temporizador*, *exportar a Word* o *diccionario*. Las flechas **↑** y **↓** recorren los resultados. Pulsa **Intro** para abrir el elegido o **Esc** para volver al texto. Si cambiaste un atajo en **F1**, verás tu combinación junto a la acción.

**Ctrl+P** abre directamente **Documentos**. Escribe parte del título, el nombre de la carpeta o ambos. Los resultados incluyen documentos de Investigación y omiten la Papelera. En *La última marea*, busca *casa isla* para ir a *La casa azul* dentro de *Parte I · La isla*. Para buscar frases en el contenido usa **Ctrl+K**.

![Acceso rápido al buscar «exportar a Word»](img/acceso-rapido.png)

## Cambia el orden de dos escenas

1. Busca *El faro dormido* en el índice. Abre el **Inspector** con **F7**. Bajo el título puedes cambiar el estado y la etiqueta. Escribe en **Sinopsis** o despliega **Notas** para añadir un apunte privado. Las flechas diagonales amplían el campo hasta ocupar el panel. Vuelve a pulsarlas para recuperar las demás secciones. Al plegar una sección verás una línea de su contenido.
2. Pulsa **Ctrl+2** para abrir **Fichas**. Los encabezados separan las partes del libro. Lee la sinopsis de *La casa azul* y arrástrala a otra posición. También puedes seleccionar una escena y pulsar Ctrl+Mayús+↑ o Ctrl+Mayús+↓.
3. Pulsa **Ctrl+3** para ver el resultado en el **Esquema**. Allí puedes comparar las palabras y las metas de varias escenas. Al volver con **Ctrl+1** encontrarás la escena que hayas elegido.
4. Para deshacer el movimiento en el índice, pulsa F6 y luego Ctrl+Z. Cuando el cursor está en el texto, Ctrl+Z deshace una edición de esa escena.

![Fichas de las ocho escenas agrupadas en tres partes](img/fichas.png)

## Comprueba el peso de una parte

En **Esquema**, pulsa la flecha de *Parte I · La isla*. Aunque pliegues la carpeta, seguirás viendo las **583 palabras** que suman sus cinco escenas en el ejemplo original. Las flechas izquierda y derecha del teclado pliegan y despliegan una carpeta seleccionada. El botón de doble flecha de la cabecera lo hace con todas. El índice del proyecto conserva su propia disposición.

La columna **Palabras** incluye el texto de la carpeta y de sus descendientes. En **Meta**, un guion largo indica que falta un objetivo. **Suma** indica que el objetivo viene de las metas interiores. **Parcial** aparece si quedan escenas o texto de carpeta sin cubrir.

Selecciona *Parte I · La isla*. Solo *El faro dormido* tiene una meta, de 450 palabras. Verás **583** en el total de la parte y **246 de 450 palabras** en el Inspector. La barra mide el avance de esa escena. Si quieres una meta para toda la parte, pulsa el lápiz y escribe la cantidad. Ese valor sustituye la suma. Ponlo a cero para volver a sumar las metas interiores. La meta de todo el libro se define en el menú del proyecto, en **Meta del manuscrito**. Cuando está definida puedes cambiarla al pie del índice.

![Esquema con sinopsis, palabras y metas por parte](img/esquema.png)

El índice aprovecha el espacio disponible para mostrar más escenas. Puedes plegar las partes que ya terminaste y guardar fichas de personajes, ideas y referencias en **Investigación**.

## Relaciona personajes, lugares y tramas

Pulsa **Ctrl+4**. En una copia nueva de *La última marea* puedes probar el Atlas con seis perfiles. Si ya tenías el ejemplo, tu versión se conserva tal como la dejaste.

1. Elige **Nuevo perfil** o **Desde Investigación** si ya escribiste sobre el personaje. Elige *Personaje*, *Lugar* o *Trama*. Completa los datos y guarda. La casilla «Vincular a…» permite añadir la escena que tenías abierta.
2. Pulsa **Vincular escenas**. Busca por título de escena o carpeta y marca las que correspondan. Puedes quitar un vínculo pulsando **Vinculada**. En **Apariciones**, elige una fila para ir directamente al texto.
3. Con el manuscrito abierto, la brújula del Inspector muestra los perfiles de la escena. El filtro **Solo en esta escena** permite volver al listado completo. En **Escenas en común** verás hasta ocho perfiles relacionados, ordenados por número de coincidencias. Pulsa uno para abrirlo.
4. Abre **Mapa de escenas** y elige una categoría. Pulsa **+** para añadir una relación o la marca de verificación para quitarla. Los títulos de columna abren el perfil y los de fila abren el texto. Usa las flechas si los perfiles ocupan varias páginas.

![Perfil de Vera y apariciones en orden de lectura](img/atlas.png)

![Mapa de escenas en modo oscuro](img/mapa-escenas.png)

Los vínculos los decides tú. Una mención en un diálogo puede importar tanto como la presencia física del personaje. Cambiar los nombres o el orden de las escenas conserva sus vínculos.

**Abrir en Investigación** abre el texto completo. El nombre, el papel o tipo, la descripción y los apuntes del perfil corresponden al título, etiqueta, sinopsis y notas de ese mismo documento. **Quitar del Atlas** separa los vínculos y conserva el documento con sus instantáneas. El texto de Investigación queda fuera de la exportación.

Usa **↑** y **↓** en el directorio para recorrer perfiles, **F2** para editar y **Intro** para abrir el documento. Pulsa **Esc** para volver a Escribir. En ventanas estrechas **Perfiles** permite volver al directorio.

## Recupera una escena

Selecciona *La casa azul* en el índice del proyecto y pulsa **Supr**. También puedes arrastrarla a **Papelera** o elegir **Mover a la papelera** con el botón derecho. La escena deja de contar para la meta del manuscrito y queda dentro del mismo archivo `.lun`. **La papelera nunca se vacía automáticamente.**

![La Papelera de Lunita con cinco elementos, una carpeta desplegada y acciones para restaurar](img/papelera.png)

1. Abre **Papelera**. El número incluye las carpetas y todo lo que contienen. Lo último que enviaste aparece arriba.
2. Abre una escena para leerla. Puedes buscar con **Ctrl+F** o seleccionar un pasaje y copiarlo con **Ctrl+C**. **Esc** vuelve a la lista. Si pulsas **Esc** de nuevo, regresas al proyecto.
3. Pulsa **Restaurar** para volver a escribir. Al restaurar una carpeta recuperas también su contenido. Si prefieres rescatar una sola escena, pulsa **Restaurar** en su fila. Pasa el puntero por el botón para consultar el destino. Si la ubicación original ya no existe, Lunita usa **Manuscrito**.

Para salir de la Papelera sin restaurar nada, elige **Escribir**, **Fichas**, **Esquema** o **Atlas** en la barra de vistas. También puedes usar **Ctrl+1** a **Ctrl+4**. Volverás al documento anterior en la vista elegida. Si ese documento ya no está disponible, Lunita seleccionará el primer texto del manuscrito o la carpeta **Manuscrito** si está vacía.

![Vista previa de la escena La casa azul en modo de solo lectura](img/papelera-lectura.png)

**Eliminar…** actúa sobre el elemento abierto. **Vaciar papelera…** afecta a todos los elementos de la papelera de esa historia. Ambas acciones piden confirmación e indican cuántos elementos, instantáneas, comentarios y vínculos del Atlas se perderán. Pulsa **Cancelar** o **Esc** para conservarlos. El borrado definitivo no se puede deshacer.

Si una versión anterior te dejó escribir en la propia carpeta **Papelera**, verás **Texto anterior de Papelera**. Ese contenido se conserva incluso después de vaciarla. **Recuperar en Investigación** lo mueve a un documento editable con su formato, sinopsis, notas e instantáneas.

## Lee una transición y escribe sin distracciones

El menú superior muestra el nombre de la vista actual. Al abrir el ejemplo se llama **Escribir**. En una ventana estrecha se reconoce por el icono de una ventana con paneles. Allí puedes cambiar de vista, elegir cómo leer el manuscrito y pasar de una escena a otra.

![Menú Escribir con escritura continua, editor dividido y concentración](img/vista.png)

Abre *El faro dormido* y pulsa **F5**. Desplázate hasta *La casa azul* para leer la transición. Una línea y el título de la siguiente escena señalan la transición. Al hacer clic en el texto de la siguiente, el Inspector pasa a mostrar sus notas. Cada escena conserva su propio historial.

![Dos escenas consecutivas separadas por una línea y el título de La casa azul](img/continuo.png)

Pulsa el botón de concentración junto a **Aa** o usa **F11** para ocultar los paneles y la barra de vistas. Al escribir se desvanecen los controles sin mover el texto. Mueve el puntero o pulsa **Tab** para volver a verlos. Con **Salir · F11**, **Esc** o **F11** vuelves a la disposición anterior. Si prefieres mantener la línea de escritura cerca del centro, abre **Ajustes → Escritura** y activa **Máquina de escribir**.

![Escritura sin paneles en el tema oscuro de Lunita](img/concentracion.png)

## Consulta tu avance y escribe con temporizador

Abre **Progreso de escritura** desde el menú del proyecto, el recuento de palabras del pie del editor o **Ctrl+5**. Pasa el puntero sobre el recuento para consultar los caracteres.

- **Meta diaria** pertenece a esta historia. Pulsa el lápiz para indicar las palabras que quieres escribir al día. Con **0** la desactivas. Para definir la meta total del manuscrito, pulsa **Fijar meta de palabras** al pie del índice. Una barra te mostrará el avance. Pulsa la barra para modificar la meta.
- **Hoy** muestra el cambio neto de palabras del manuscrito durante el día local. Cuenta pegados, borrados, deshacer, rehacer y restauraciones de texto. Una sesión de revisión puede terminar con un valor negativo. Reordenar el índice, restaurar un elemento de la papelera, escribir en Investigación o cambiar los metadatos deja el recuento diario intacto.
- **Últimos 7 días** y **Racha** se refieren a hoy. La racha cuenta los días seguidos con saldo positivo y te da hasta medianoche para continuar la del día anterior. Usa las flechas para recorrer la gráfica de siete en siete días y **Hoy** para volver. El historial empieza cuando editas la historia con esta versión.
- **Sesión de escritura** ofrece 10, 25 o 45 minutos. El lápiz permite elegir entre 1 y 180. Pulsa **Empezar** para volver al texto. Abre de nuevo **Ctrl+5** para pausar, reanudar o finalizar. Al agotarse el tiempo verás un aviso y podrás seguir escribiendo. La sesión excluye las pausas, incluso si escribes durante ellas. El saldo diario incluye todos los cambios.

![Progreso de escritura con datos de ejemplo, incluidos los recortes de un día de revisión](img/progreso.png)

La captura utiliza un historial de prueba. El reloj y el resumen de la última sesión duran hasta que cierres o cambies de proyecto. La meta diaria y el historial viajan dentro del archivo `.lun`.

## Consulta una referencia mientras escribes

Elige **Escribir → Editor dividido** o pulsa **Ctrl+Mayús+D**. Aparecerá la misma escena en dos paneles. Abre *Mapa de la isla* desde **Investigación** en uno de ellos. Su candado permite dejarlo en modo de lectura. Cambia de panel con **F8** o haciendo clic en el texto.

Si ya usabas Ctrl+Alt+D, seguirá funcionando cuando esté libre. Algunos escritorios usan esa combinación para mostrar el escritorio. Puedes elegir otra con **F1**.

![Dos paneles del editor en modo oscuro](img/division.png)

La vista dividida y la escritura continua se alternan. Activar una cierra la otra. Si ambos paneles muestran la misma escena, comparten el texto y mantienen el cursor y el desplazamiento por separado. La cabecera activa está resaltada. El número de panel junto al recuento inferior coincide con el de la cabecera y, si hay espacio, aparece el nombre de la escena. Selecciona un fragmento para ver su extensión. Si apenas hay altura para los dos paneles apilados, el botón **T** de la cabecera activa reúne las opciones de formato.

![Las palabras «Tres destellos» seleccionadas, con acciones de formato y recuento en el pie](img/seleccion.png)

## Ortografía y autocorrección

Prueba a pegar «Un pajaro voló sobre la la casa». El subrayado ondulado marca *pajaro*. La línea recta bajo el segundo *la* señala una posible repetición. Puedes hacer clic derecho sobre cada aviso o situar el cursor en la palabra y pulsar **Mayús+F10** para ver las sugerencias.

![Revisión del manuscrito con el contexto de «pajaro», la sugerencia «pájaro» y los ajustes del corrector](img/ortografia.png)

1. Pulsa **F3** o elige **Aa → Revisar**. El panel de Ortografía empieza en el cursor. Si quieres revisar el libro, abre **Esta escena** y elige **Todo el manuscrito**. Lunita sigue el orden del índice, incluye el texto de las carpetas y deja fuera Investigación y Papelera.
2. Elige una sugerencia con **↑** y **↓**. **Intro** la aplica y busca el siguiente aviso. Para avanzar sin cambiar el texto usa **→** o **F3**. Para regresar, **←** o **Mayús+F3**. **Esc** cierra el panel.
3. Si acabas de aplicar un cambio, **Ctrl+Z** lo deshace desde el panel aunque ya estés en otra escena. **Ctrl+Mayús+Z** lo rehace.
4. Si escribiste «muy muy lejos» a propósito, elige **Conservar repetición**. Para las palabras desconocidas, **Omitir** oculta solo esa aparición e **Ignorar todas** oculta la palabra durante la sesión. **Diccionario → Revisar omisiones** recupera esos avisos.

**Nombres propios.** Elige **Añadir al diccionario** para que Lunita recuerde un nombre de personaje o un topónimo inventado en esta historia. Se guarda en el archivo `.lun`. Si en otra escena te equivocas por una letra, puede aparecer la grafía guardada entre las sugerencias. Abre **Diccionario** para buscar y quitar términos. **Deshacer eliminación** recupera el último que retiraste.

**Mientras escribes.** El subrayado viene activado y puedes desactivarlo sin perder la revisión con F3. Si también quieres sustituciones automáticas, activa **Autocorregir al escribir** en el panel o en **Ajustes → Ortografía**. Escribe «arbol» y pulsa espacio o Intro. Lunita lo cambia por «árbol». Un **Ctrl+Z** recupera «arbol» y conserva el espacio o el salto de línea. El texto que pegues se mantiene tal como lo pegaste.

La revisión en español funciona en tu equipo con [Spellbook y el diccionario panhispánico RLA-ES](../crates/proofreading/assets/ORIGEN.md). El corrector reconoce palabras y repeticiones contiguas. Las decisiones que dependen del sentido de una frase, como elegir entre «si» y «sí», quedan en tus manos.

## Buscar y reemplazar

Si quieres cambiar el nombre de un personaje, abre *El faro dormido* y pulsa **Ctrl+H**. Escribe *Vera*, pasa al segundo campo con **Tab** y escribe *Irene*. El nombre de la escena aparece encima de los resultados.

![Búsqueda de Vera en El faro dormido con la segunda de tres coincidencias seleccionada y el nombre Irene listo para sustituirla](img/reemplazar.png)

- **Aa** distingue *Vera* de *vera*. **Palabra completa** evita que *mar* coincida dentro de *marea*. Los dos filtros se pueden combinar.
- Elige una fila con el ratón o con **↑** y **↓**. **Reemplazar** cambia esa aparición, conserva los dos campos y selecciona la siguiente. También puedes usar **Ctrl+Intro** o pulsar **Intro** desde el segundo campo.
- **Reemplazar todo** modifica las coincidencias pendientes de la escena activa, incluidas las que estén fuera de la lista visible. Si dejas el segundo campo vacío, las borras. Una sustitución de *mar* por *marea* deja intacto el texto recién insertado durante esa búsqueda.
- **Deshacer** revierte el último reemplazo sin cerrar el diálogo. Después de salir con **Esc**, **Ctrl+Z** en el editor deshace todo el lote en un solo paso.

Para localizar texto sin editarlo, usa **Ctrl+F** en la escena o **Ctrl+K** en el proyecto. La búsqueda de proyecto incluye títulos, sinopsis, notas y etiquetas. Muestra hasta 100 documentos y permite abrirlos. La vista de escena enseña hasta 500 coincidencias a la vez y repone filas al reemplazar.

### Expresiones regulares opcionales

El botón **`.*`** activa los patrones. Por defecto, los puntos, paréntesis y demás signos se buscan literalmente. Para cambiar *Vera (12)* por *Vera 12*, activa el botón, busca `Vera \((\d+)\)` y escribe `Vera $1` en el segundo campo. También puedes usar `${nombre}` para un grupo con nombre y `$$` para escribir un signo de dólar.

Lunita ignora las coincidencias de longitud cero. Si el patrón es inválido o el reemplazo menciona un grupo inexistente, verás un aviso y se conservará el texto. La [sintaxis de regex de Rust](https://docs.rs/regex/latest/regex/#syntax) admite grupos y alternativas. Las búsquedas con referencias hacia atrás o condiciones de anticipación y retrospección quedan fuera de esa sintaxis.

## Comenta un fragmento

1. Selecciona una frase y pulsa **+** junto a **Comentarios** en el Inspector. También puedes usar **Ctrl+Alt+M**, el bocadillo de la barra flotante o **Comentar selección** con el botón derecho.
2. Escribe una nota. **Intro** añade una línea y **Ctrl+Intro** guarda. Una marca verde agua indica los pasajes pendientes de revisión.
3. El número junto a **Comentarios** indica cuántos quedan pendientes en la escena. Pulsa una cita para seleccionar su fragmento en el manuscrito. Abre **…** para leer el comentario completo, editarlo o eliminarlo con confirmación.
4. **Resolver** retira la marca sin borrar el comentario. Para recuperarlo, ve a **Resueltos** y pulsa **Reabrir**.
5. Con **Ctrl+Mayús+M** o **… → Ver todos los comentarios** puedes consultar la lista completa y alternar entre **Documento** y **Proyecto**.

![Comentarios pendientes y sus citas en El faro dormido](img/comentarios.png)

En **Documento** se muestran primero las notas bajo el cursor. A partir de cinco comentarios, o al elegir **Proyecto**, puedes filtrar por texto de la nota, cita original o título. Escribe *estacion* para encontrar *estación* y pulsa **Intro** para ir al primer resultado.

Cada nota conserva una cita breve del texto seleccionado. Al escribir antes del fragmento, la marca se desplaza con él. Si lo borras o restauras otra versión del texto, la nota puede quedar **Sin vínculo**. Puedes deshacer el cambio de texto, o seleccionar un fragmento nuevo en el mismo documento, volver a **Comentarios** y pulsar **Vincular a la selección**.

Las notas de documentos enviados a Papelera permanecen ocultas hasta que los restaures. Los comentarios se guardan en el proyecto y en sus copias de seguridad. Se excluyen de la exportación y del texto que copies al portapapeles. Quien reciba el archivo `.lun` completo sí podrá leerlos.

## Ensaya un final distinto

1. Abre una escena, haz clic en el reloj del Inspector o pulsa **F9**, elige **Nueva instantánea** y ponle un nombre como *Antes de cambiar el final*.
2. Reescribe el último párrafo. Por ejemplo, añade una frase que cambie el sentido de la escena.
3. Vuelve a **F9** y elige la instantánea. A la izquierda, **Actual** resalta en verde agua lo que añadiste. A la derecha, **Instantánea** marca en color albaricoque lo que retiraste. Cada texto tiene su propio desplazamiento. En una ventana estrecha puedes alternar entre las dos pestañas.
4. Usa las flechas del centro para ir al cambio anterior o al siguiente. Cuando hay varios, un subrayado identifica el fragmento activo. Pulsa el contador para volver a él después de desplazarte. Si ves *Actual · +10 palabras*, la escena de hoy tiene diez palabras más que la instantánea.
5. **Cancelar** deja ambas versiones intactas. **Restaurar instantánea** sustituye la escena y conserva el texto que acabas de reemplazar como *Antes de restaurar*.

Si solo cambió el formato, el diálogo te lo indica. Si una reescritura es muy extensa, Lunita puede mostrar las diferencias por bloques. En ese caso, cada bloque señala una zona revisada que puede incluir palabras sin cambios.

El número junto al reloj indica las instantáneas guardadas de la escena actual. Las fechas se muestran en hora local. También puedes seleccionar una versión con **Tab** y abrirla con **Intro**.

![Historial de El faro dormido con dos instantáneas y su hora local](img/historial.png)

![El cambio 2 de 4 destaca «Dos» y «Tres» en la escena de 256 palabras y su instantánea de 246](img/comparar.png)

## Comparte tu manuscrito

Pulsa **Exportar** en la barra superior. En ventanas pequeñas, abre el menú de la historia y elige **Exportar manuscrito**. También puedes pulsar **Ctrl+Mayús+E**. En una ventana amplia verás a la izquierda las secciones incluidas, en orden, y el total de palabras del texto. En el Inspector, pulsa la flecha junto a la etiqueta y usa el interruptor **Incluir al exportar** para decidir si se incluye el texto de ese documento. Puedes excluir la introducción de una parte y conservar sus escenas.

| Destino | Elige |
| --- | --- |
| Enviar a una persona que edita en Word o LibreOffice | **Word** (.docx) conserva los niveles de título y los estilos de texto. |
| Compartir un libro paginado o imprimirlo | **PDF** conserva el papel, los márgenes, las fuentes y la numeración. |
| Leer en un libro electrónico | **EPUB** adapta el texto al lector e incluye un índice navegable. |
| Compartir un solo archivo que se abre en el navegador | **Web** (.html) |
| Seguir trabajando en otro editor | **Markdown** (.md) o **Texto** (.txt) |

![Ventana de exportación con el índice de La última marea, recuentos y selección de EPUB](img/compilar.png)

La autoría es opcional. Si usas títulos de trabajo como «Aquí descubren la pista», desmarca **Incluir títulos de escena**. Los títulos de las partes permanecen. En EPUB, los nombres ocultos se sustituyen por secciones numeradas también en el índice. Las sinopsis, las notas privadas, Investigación y Papelera quedan fuera.

Elige un nombre nuevo y pulsa **Exportar**. Para encontrar el archivo, pulsa **Ver en la carpeta** en el aviso de confirmación. Lunita guarda los cambios pendientes antes de exportar y conserva cualquier archivo que ya esté en la ubicación elegida. El formato, la autoría y la opción de mostrar títulos se recuerdan mientras esa historia esté abierta.

Para traer un manuscrito de Word, pulsa **Ctrl+Mayús+O**, elige el DOCX e indica dónde guardar el nuevo `.lun`. Lunita usa los niveles de título para separar el texto en partes y escenas. Comprueba la [lista de elementos que se convierten](formato-lun.md#importar-una-historia) antes de empezar a editar.

## Recupera una historia completa

1. En el menú del proyecto elige **Copias de seguridad** o pulsa **Ctrl+Alt+B**. **Crear copia** guarda los cambios pendientes antes de archivar el proyecto entero. La copia incluye el contenido de la papelera y las instantáneas.
2. En **Inicio → Copias** también encontrarás las copias de historias que cambiaste de sitio o quitaste de Recientes. Puedes buscar por título o ruta.
3. Elige una fecha y pulsa **Recuperar…**. Revisa el nombre y la carpeta de destino. **Recuperar y abrir** verifica la copia y la abre en un nuevo archivo `.lun`. Si el nombre ya existe, elige otro. El original se conserva.
4. Para quitar una copia, pulsa su papelera y confirma **Eliminar copia**. Se elimina únicamente esa copia.

![Copias de seguridad de La última marea](img/copias.png)

Las **copias automáticas** están activadas de inicio. Lunita archiva los cambios cada 15 minutos y al salir de una historia. Si ya existe una copia de esa revisión, evita duplicarla. Conserva las diez automáticas más recientes por ruta y todas las manuales hasta que decidas eliminarlas. Puedes desactivar la opción en este equipo. El autoguardado seguirá funcionando.

El icono junto a **En este equipo** copia la ruta de la carpeta. Los archivos se guardan en el disco local sin cifrar. Las copias anteriores pueden contener textos que ya hayas borrado de la papelera. Conserva también una copia en otro dispositivo para proteger tu historia de una avería del disco.

## Guarda una copia y vuelve mañana

Desde el menú del proyecto elige **Guardar una copia** o pulsa **Ctrl+Mayús+S**. Usa un archivo nuevo, preferiblemente en otro disco. Las instantáneas viven dentro del mismo `.lun`, así que conviene mantener también esa copia independiente.

La marca de verificación al pie del editor confirma el guardado. Pasa el puntero para ver el estado y la ruta del archivo. Si aparece **Cambios sin guardar**, deja abierta la ventana. Puedes **Reintentar** o **Guardar copia** en una ubicación disponible con un nombre nuevo. Si también falla la copia, verás el motivo bajo el aviso original. Una copia correcta incluye las ediciones pendientes en el momento de solicitarla. Seguirás trabajando en el original.

Para volver a Inicio, pulsa la luna de la esquina superior izquierda o **Ctrl+Mayús+W**. **Recientes** muestra cuándo se modificó el archivo, siempre que la ubicación esté disponible. Pulsa una fila para abrir la historia. Para quitarla de la lista, pasa el puntero por la fila o usa **Tab** hasta enfocar la **×**. El archivo permanece en el disco.

![Inicio con ocho proyectos recientes y el enlace Abrir ejemplo](img/recientes.png)

Para cerrar la aplicación usa la **X de la ventana**, **Salir de Lunita** en el menú del proyecto o **Ctrl+Q**. Lunita espera a que se guarden los cambios pendientes. La posición de los controles de ventana depende del escritorio de Linux.

## Crea tu propia historia

Desde Inicio, elige **Nueva historia** o pulsa **Ctrl+N**. Escribe el título y elige una estructura inicial. Podrás cambiarla mientras escribes.

- **En blanco** abre un primer capítulo vacío.
- **Novela** crea la primera parte, un capítulo y dos carpetas en Investigación para personajes y lugares.
- **Relato** organiza el manuscrito en Inicio, Nudo y Desenlace.

![Nueva historia con la plantilla Novela y el nombre propuesto para el archivo](img/nueva-historia.png)

En **Guardar en**, conserva la carpeta propuesta o pulsa **Cambiar…** para elegir otra. El lápiz permite escribir la ubicación completa. Pulsa **Crear historia** para entrar en el editor. Lunita guarda automáticamente tus cambios en el archivo `.lun`.

Si ya tienes un proyecto de Scrivener, revisa la [guía de importación](formato-lun.md#importar-una-historia) antes de convertirlo.

### Portada y páginas

1. Elige **PDF → Portada y páginas** o **EPUB → Portada del libro**. Selecciona o arrastra un JPEG o PNG de hasta 24 MiB y 24 megapíxeles. La imagen se ajusta completa a la página sin recortarla. La cruz junto a **Cambiar portada** permite quitarla.
2. En PDF puedes empezar con **Novela**, **Manuscrito para revisión** o **Letra grande**. Ajusta papel, márgenes, fuente, tamaño, interlineado, espacio entre párrafos, sangría y justificación. Si abres la historia en otro equipo sin la fuente elegida, el sistema la sustituirá.
3. Elige qué mostrar en **Cabecera** y **Pie de página**. Por ejemplo, puedes poner la sección arriba y el número abajo. La numeración empieza en 1 después de la portada. Si ocultas los títulos, la cabecera de sección solo utiliza títulos visibles. La autoría queda en blanco si no has firmado.
4. Pulsa **Ver muestra** para comprobar la composición con el título de la historia y dos párrafos de ejemplo. **Guardar diseño** guarda la portada y los ajustes en el archivo `.lun`, aunque cierres la ventana sin exportar. Se reutilizan al abrir la historia y en sus copias. El EPUB comparte la portada y deja la maquetación del texto al lector.

![Diseño del PDF con portada, papel, tipografía, cabecera y pie](img/diseno-pdf.png)

#### Opciones avanzadas de PDF

Puedes dejar ambos campos vacíos. El CSS tiene prioridad sobre los controles de cada elemento. Las plantillas conservan lo que hayas escrito en estos campos. Por ejemplo, para dar color a los capítulos y alinear el pie a la derecha, escribe lo siguiente en **CSS del PDF**.

```css
h2 { color: #8c4641; font-weight: bold; }
footer { text-align: right; }
```

Cada regla acepta un selector. Usa `h1` para el título, `h2` para secciones y separadores, `p` para la prosa, `.autor` para la firma, `.intro` para la dedicatoria, `header` para la cabecera o `footer` para el pie. Se admiten `font-family`, `font-size` en puntos, `font-weight` (normal o bold), `font-style` (normal o italic), `color` en hexadecimal de seis cifras y `text-align` (left, center, right o justify). En los párrafos puedes ajustar `line-height` de 1 a 3, `text-indent` y `margin-bottom` en puntos.

Para incluir una dedicatoria bajo la firma, escribe en **HTML inicial** un fragmento como este.

```html
<p><em>Para quienes vuelven al mar.</em></p>
```

Usa párrafos `<p>` y las marcas `<strong>`, `<em>`, `<u>`, `<s>` o `<br/>`, sin atributos. Cierra cada etiqueta y escribe `&amp;` para representar el carácter &. Solo se admite este subconjunto de HTML y CSS. Lunita trabaja sin conexión, sin scripts ni recursos externos.

#### Miniaturas de las historias en Linux

Los gestores compatibles con Freedesktop pueden mostrar la portada de cada archivo `.lun` al activar las vistas previas. El icono general sigue disponible para historias sin portada, vistas de iconos pequeños y escritorios que no muestran miniaturas. La disponibilidad en Flatpak depende del acceso a la caché del escritorio. Consulta la [guía de instalación](../packaging/linux/LEEME.md#miniaturas-de-portada).
