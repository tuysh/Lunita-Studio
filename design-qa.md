# Revisión visual de Lunita Studio 1.2.0

18 de diciembre de 2026 · Linux x86-64 · GPUI · Tema claro

## Referencia y método

La [referencia visual](docs/diseno/referencia.png) es el boceto generado para combinar la página clara y el índice de las primeras propuestas con la barra vertical de la tercera. La [captura del editor](docs/img/seleccion.png) procede de la aplicación de escritorio compilada. Las dos imágenes muestran *La última marea*, con la Parte I abierta, *El faro dormido* activo, «Tres destellos» seleccionado, el Inspector cerrado y la página al comienzo de la escena.

| Referencia de diseño | Aplicación nativa |
| --- | --- |
| [![Boceto de la página con la barra de vistas](docs/diseno/referencia.png)](docs/diseno/referencia.png) | [![Ventana real con la misma selección](docs/img/seleccion.png)](docs/img/seleccion.png) |

La ventana maximizada, el boceto, la [primera captura](docs/diseno/primera-pasada.png) y la final miden **1 561 × 1 008 px**. Se compararon enteras a la misma escala y por regiones a 1:1, sin estirar ni recortar las ventanas. La referencia se tomó a densidad 1×. La aplicación usó X11, Xvfb, Xfwm4, Mesa llvmpipe y escala del 100 %. Un píxel lógico de GPUI corresponde a un píxel de imagen. No hay navegador ni dimensiones CSS en esta aplicación.

La franja izquierda de la ventana real termina a 340 px del borde. La página queda libre de controles permanentes entre el título y el primer párrafo. El inicio del título y la primera letra comparten margen. Al final de la columna se ven el recuento y la marca de guardado. Los saltos de línea varían ligeramente porque la aplicación compone el texto real en Source Serif 4. El ejemplo conserva su contenido y la meta de 2 400 palabras.

## Hallazgos y correcciones

| Prioridad | Qué se observó en la [primera pasada](docs/diseno/primera-pasada.png) | Cambio y comprobación |
| --- | --- | --- |
| P2 | La barra de selección tapaba parte de «Ahora, veinte años después» tanto en el boceto como en la primera implementación. | Se redujo su altura y se busca el espacio entre párrafos. En la [captura final](docs/img/seleccion.png), al revisar los 500 × 166 px desde (420, 266), la línea anterior y la selección se leen enteras. Esc conserva la selección y retira las herramientas. |
| P2 | Los rectángulos superpuestos de Fichas podían confundirse con el editor dividido. En Investigación y Papelera costaba identificar qué se podía desplegar. | Se usó una cuadrícula para Fichas y flechas para las ramas. En los 352 × 630 px desde la esquina superior izquierda se distinguen las cuatro vistas, la activa y los niveles del árbol. Los mismos botones llevan a [Fichas](docs/img/fichas.png), [Esquema](docs/img/esquema.png) y [Atlas](docs/img/atlas.png). |
| P2 | La meta del libro carecía de unidad y la última línea de prosa quedaba demasiado cerca del pie. | La esquina inferior izquierda muestra «717 de 2 400 palabras». El pie deja una franja libre entre la última línea visible y el recuento de la selección. Se comprobó en [escritura](docs/img/escritura.png) y en [modo oscuro](docs/img/noche.png). |
| P1 | En Xfce, Ctrl+Alt+D ocultó la ventana durante la prueba de división. | Ctrl+Mayús+D abre y cierra [los dos paneles](docs/img/division.png) en la misma sesión. El pie identifica la escena enfocada. Se conserva el atajo anterior donde está libre y se respetan las asignaciones personales. |

La segunda captura y la repetición con el ejecutable del [cambio 5609c0e](https://github.com/tuysh/Lunita-Studio/commit/5609c0ecb4267fdbd43efecfe46aed46a34e631c) dieron el mismo archivo de selección. Su SHA-256 es `5a5be95441f79bee71a30de1d8d34efa4941e44a877f9fd375fc25842824be9e`.

## Comprobaciones de interacción

- Se recorrieron las cuatro vistas con el ratón y el teclado. Se plegó el índice, se abrió el [Inspector](docs/img/inspector.png), se ocultó la barra desde Preferencias y se volvió a escribir.
- Se verificaron el formato de un pasaje, el menú [Aa](docs/img/formato.png), un comentario anclado, la revisión con F3, la [comparación de instantáneas](docs/img/comparar.png) y la salida con Esc.
- Se revisaron las ventanas de 1 440 × 928, la [bienvenida](docs/img/inicio.png), [Nueva historia](docs/img/nueva-historia.png) y [ocho proyectos recientes](docs/img/recientes.png). Con el AppImage a 700 × 460 y 200 % de escala se creó y guardó *La víspera de Inés*. Se recorrieron el índice, el Inspector, las cuatro vistas y Concentración. El formulario se desplaza en una sola columna. Los paneles se superponen a la página cuando el ancho disponible es insuficiente.
- En el AppImage de prueba se seleccionó «Tres destellos» y se añadió un comentario desde la barra flotante. Tras visitar las cuatro vistas, dividir el editor y volver a abrir la historia, se comprobó que la cita y sus posiciones se conservaban en el proyecto y en la copia automática.
- Se verificó minimizar, restaurar, maximizar y cerrar con cambios pendientes. La prueba de Wayland cubrió pegado, guardado y deshacer. Las capturas de referencia se tomaron en X11.

## Alcance pendiente

No quedan hallazgos visuales de prioridad P0, P1 o P2 abiertos en las vistas examinadas. Queda por contrastar el aspecto en monitores físicos de alta densidad y con otros controladores de Linux. En texto sin separación entre párrafos puede faltar un hueco libre para la barra flotante. Esc permite consultar el contexto y **Aa** mantiene disponibles las acciones de formato.

final result: passed
