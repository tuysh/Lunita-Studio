# Medir el editor en Linux

## Actividad de GPUI en X11

Se usó como referencia la compilación de Lunita 1.3.0 con los cambios de texto, dibujo y memoria descritos en el [ensayo de escritura](#reposo-y-escritura-en-lunita-studio-130). Tanto la referencia como la versión nueva usaron la misma configuración de glibc. Los dos ejecutables se alternaron en la misma máquina virtual con Debian 13, Rust 1.100.1, Xvfb a 1440 × 900 y Mesa 25.0.7 con Vulkan por software. Se conservó el corrector activo, el autoguardado y la resolución original.

Se alternaron primero tres rondas y luego dos con el orden inicial invertido. Cada ronda usó procesos independientes para dos casos. En `writing` se midieron 10 segundos de reposo con una escena de 50 000 palabras y se tecleó una frase de 62 caracteres a cinco pulsaciones por segundo, con autoguardado. En `typing-5hz` se midieron 36 teclas a la misma velocidad, muestreando la pantalla. La CPU se expresa como porcentaje de un núcleo y los percentiles se calculan por proceso.

| Medianas de cinco rondas | [Antes](performance/x11-antes.jsonl) | [Después](performance/x11-despues.jsonl) |
| --- | ---: | ---: |
| CPU en reposo | 1,30 % | 0,00 % |
| Cambios de contexto por segundo en reposo | 62,50 | 0,00 |
| RAM en reposo, RSS | 161,18 MiB | 162,86 MiB |
| RAM al escribir, RSS | 161,29 MiB | 163,01 MiB |
| CPU al escribir la frase | 28,99 % | 30,23 % |
| Última tecla hasta verificar el guardado | 515 ms | 529 ms |
| Tecla a pantalla, mediana | 43,69 ms | 39,42 ms |
| Tecla a pantalla, percentil 95 | 98,46 ms | 83,82 ms |
| CPU en la prueba de latencia | 33,56 % | 31,60 % |

El beneficio consistente fue el reposo. Durante las cinco pausas el consumo con el parche osciló entre 0 y 0,1 % de un núcleo. El tiempo mediano hasta el primer texto en `writing` pasó de 3,16 a 3,29 s. La memoria residente aumentó unos 1,7 MiB de mediana, con intervalos solapados. La CPU al escribir subió en la prueba de texto con autoguardado y bajó en la de latencia. La variación entre rondas fue mayor que esas diferencias. No hay evidencia de una reducción sostenida de RAM o CPU al escribir. Se conservaron entre 49 y 51 caracteres en el guardado intermedio y se comprobó el texto final completo en todos los casos.

En una prueba adicional de 30 segundos con un documento corto, la CPU pasó de 1,20 % a 0,033 % y el hilo principal pasó de 62,23 a 0 cambios de contexto voluntarios por segundo. En ambos casos se dibujó y guardó la primera tecla, se ocultó y restauró la ventana y se verificó otra tecla. La comparación de ocho estados gráficos estabilizados produjo imágenes idénticas, incluidos los temas claro y oscuro, el editor dividido y el texto en negrita.

En X11, GPUI 0.3.0 consultaba si había trabajo en cada intervalo de refresco, incluso con la ventana quieta. El [parche para Linux](../packaging/linux/gpui-0.3.0-x11.patch) reúne las peticiones de cada ventana. El primer cambio despierta el bucle de eventos. Si llegan más peticiones se mantiene el ritmo de pantalla, y si no llega ninguna al siguiente intervalo se retira el temporizador. Se conservan los eventos de exposición, la reanudación tras restaurar y los reintentos del controlador. Wayland usa su propio mecanismo.

La medida de cambios de contexto cuenta las veces que el hilo principal cedió voluntariamente el procesador por segundo según `/proc/PID/status`. Incluye esperas ajenas al dibujo. El tiempo de CPU de todo el proceso se mide en intervalos de 10 ms. Un resultado del 0 % indica que no se acumuló un incremento visible en ese contador.

### Compilador y renderizado

Se hicieron tres pruebas de 36 teclas por variante, alternando el orden. Cambiar solo `lunita-ui` de `opt-level="s"` a `opt-level=2` y `codegen-units=1` aumentó el ejecutable en 789 248 bytes. El consumo al teclear pasó del [30,49 %](performance/x11-ensayo-referencia.jsonl) al [32,18 %](performance/x11-ensayo-opt2.jsonl) de un núcleo y la mediana de la latencia pasó de 38,69 a 39,51 ms. Se mantuvo el perfil de compilación anterior.

También se probó limitar Mesa a un hilo mediante `LP_NUM_THREADS=1` en un prototipo que detenía el temporizador inmediatamente después de pintar. La CPU bajó del [31,33 %](performance/x11-ensayo-prototipo.jsonl) al [28,40 %](performance/x11-ensayo-prototipo-1h.jsonl), pero la mediana de latencia subió de 38,73 a 50,54 ms. Se dejó la elección de hilos al controlador. La comparación principal utiliza el temporizador definitivo, que mantiene la cadencia de pantalla durante ráfagas de eventos.

### Repetir la comparación

Usa una pantalla virtual privada. El primer paso conserva el ejecutable original antes de compilar el que utiliza el empaquetador. La prueba `wake` verifica la primera tecla después de un periodo de reposo y otra después de ocultar y restaurar la ventana. Comprueba el cambio visible y los caracteres guardados en SQLite.

```sh
cargo build --release --locked -p lunita-studio
lab=$(mktemp -d)
cp target/release/lunita-studio "$lab/base"
python3 scripts/package_linux.py --build-only
export LUNITA_PRIVATE_XVFB=1 GPUI_X11_SCALE_FACTOR=1
export GLIBC_TUNABLES='glibc.malloc.arena_max=2:glibc.malloc.trim_threshold=131072:glibc.malloc.tcache_count=2'
xvfb-run -a -s '-screen 0 1440x900x24' python3 scripts/measure_linux.py \
  target/release/lunita-studio --compare "$lab/base" --comparison-output "$lab/antes.jsonl" \
  --runs 5 --idle 10 --cases writing typing-5hz > "$lab/despues.jsonl"
xvfb-run -a -s '-screen 0 1440x900x24' python3 scripts/measure_linux.py \
  target/release/lunita-studio --compare "$lab/base" --comparison-output "$lab/ocultar-antes.jsonl" \
  --runs 1 --idle 30 --cases wake > "$lab/ocultar-despues.jsonl"
python3 scripts/summarize_linux.py "$lab"/*.jsonl
```

## Reposo y escritura en Lunita Studio 1.3.0

Se midió una escena de **50 000 palabras** con la ventana enfocada, corrección ortográfica activa y preferencias predeterminadas. La comparación usa dos compilaciones `release` de la misma copia de trabajo a partir de `e749de4`. Ambas incluyen los cambios de búsqueda y persistencia descritos [más abajo](#búsqueda-y-revisión-de-escenas-largas). Se alternó el orden de ejecución entre rondas, con un proceso nuevo por prueba. Las cifras de la tabla son medianas de tres procesos por columna.

| Prueba `writing` | [Antes](performance/escritura-base.jsonl) | [Después con el ajuste de Linux](performance/escritura-linux.jsonl) |
| --- | ---: | ---: |
| RAM al acabar 10 s de reposo, RSS | 172,15 MiB | 162,10 MiB |
| RAM en reposo, PSS | 162,08 MiB | 152,04 MiB |
| CPU en reposo, un núcleo | 1,00 % | 1,10 % |
| RAM al escribir, RSS | 172,23 MiB | 162,33 MiB |
| RAM al escribir, PSS | 162,16 MiB | 152,27 MiB |
| CPU al escribir, un núcleo | 30,45 % | 22,55 % |
| RAM tras guardar, RSS | 173,03 MiB | 162,46 MiB |
| Última tecla hasta verificar el texto | 518 ms | 509 ms |

La RAM bajó en las tres rondas. Al escribir, la CPU osciló entre el 27,94 % y el 30,99 % antes, y entre el 22,15 % y el 27,69 % después. La primera pareja apenas se diferenció. No se observó un ahorro de CPU en reposo. El autoguardado intermedio conservó 50 o 51 caracteres de la frase de 62 y el texto final coincidió en todos los procesos.

El [ejecutable directo anterior](performance/escritura-base-directa.jsonl) y el [nuevo sin ajuste de glibc](performance/escritura-directa.jsonl) se compararon en otra serie de tres rondas. El RSS en reposo pasó de 173,13 a 175,08 MiB y al escribir de 173,22 a 175,18 MiB. La CPU en reposo pasó de 1,30 % a 1,10 % y al escribir de 34,47 % a 29,40 %. El ahorro de memoria sostenido solo apareció con el ajuste del asignador. Las dos series se ejecutaron en momentos distintos y cada una tiene su propia referencia.

La latencia se midió por separado con `typing-5hz`, tres rondas y otras cuatro con el orden inicial invertido. En cada una se verificaron 36 pulsaciones por versión. La mediana de las siete medianas de tecla a pantalla pasó de 46,79 a 44,27 ms y la mediana de los percentiles 95 de 144,04 a 87,15 ms. Hubo variaciones grandes entre procesos. El tiempo hasta el primer texto visible en los diez arranques de cada versión pasó de 3,07 a 3,23 s de mediana. Se compararon además ocho estados de la ventana una vez estabilizados, incluidos los dos temas, la vista dividida, la selección y la negrita. Los píxeles coincidieron en los ocho.

### Qué se cambió y cómo repetir la prueba

El editor aprovecha el fondo de la ventana, prepara el texto sin formato con un único tramo y pinta los subrayados sin crear una lista por palabra. Los atajos reutilizan los identificadores de las acciones. El diccionario reasigna siete marcas al compilar. Se evitan 1 006 824 bytes de cadenas temporales al cargarlo, aunque el motor sigue construyendo su índice al usarlo por primera vez.

AppImage y Flatpak configuran glibc para limitar a dos las áreas de asignación, devolver bloques libres a partir de un umbral de 128 KiB y guardar hasta dos bloques por clase de tamaño en la caché de cada hilo. AppImage respeta ajustes explícitos del usuario. El ejecutable directo conserva la configuración del sistema. Para usar el mismo ajuste en un ejecutable local de Linux con glibc basta con aplicarlo al proceso de Lunita.

```sh
GLIBC_TUNABLES='glibc.malloc.arena_max=2:glibc.malloc.trim_threshold=131072:glibc.malloc.tcache_count=2' \
  target/release/lunita-studio
```

Para repetir la serie con el ajuste de los paquetes, apunta `antes` al ejecutable de referencia y ejecuta desde la raíz del proyecto.

```sh
cargo build --release --locked
export LUNITA_PRIVATE_XVFB=1 GPUI_X11_SCALE_FACTOR=1
prueba=$(mktemp -d)
mkdir -p "$prueba/usr/bin"
ln -s "$PWD/target/release/lunita-studio" "$prueba/usr/bin/lunita-studio"
cp packaging/linux/AppRun "$prueba/AppRun"
xvfb-run -a -s '-screen 0 1440x900x24' python3 scripts/measure_linux.py \
  "$prueba/AppRun" --compare "$antes" --comparison-output antes.jsonl \
  --runs 3 --idle 10 --cases writing typing-5hz > despues.jsonl
python3 scripts/summarize_linux.py antes.jsonl despues.jsonl
```

Para ampliar la medición de latencia, intercambia los ejecutables y usa `--runs 4 --idle 0 --cases typing-5hz` con archivos de salida nuevos. Para medir el ejecutable sin el ajuste, sustituye `"$prueba/AppRun"` por `target/release/lunita-studio` y usa nombres de salida nuevos. Se usó Debian 13 x86-64 con glibc 2.41, Rust 1.100.1, Xvfb a 1440 × 900 y Vulkan por software con Mesa 25.0.7 y LLVM 19.1.7. La primera serie usó el ejecutable con las variables de memoria de los paquetes y la ampliación usó el lanzador AppRun. Ambas se ejecutaron directamente en el sistema anfitrión. El controlador gráfico trabaja en la CPU de la máquina virtual. Los resultados no predicen el consumo de una GPU física ni el de otro entorno de ejecución.

## Lunita Studio 1.2.0

Con el subrayado ortográfico activo y **1 000 escenas**, Lunita 1.2.0 usó **172,05 MiB de RAM** al abrir el proyecto y **172,20 MiB** tras 400 cambios de escena. La CPU en reposo fue del **0,37 % de un núcleo**, medida durante 30 segundos. En Inicio, sin proyectos recientes, la ilustración apareció a los 1 733 ms y el proceso ocupaba 178,36 MiB.

### Memoria y navegación

| 1 000 escenas | Subrayado activo | Desactivado desde el arranque |
| --- | ---: | ---: |
| Primer texto visible | 1 568,95 ms | 1 555,01 ms |
| RSS al abrir | 172,05 MiB | 161,81 MiB |
| PSS al abrir | 150,74 MiB | 140,50 MiB |
| Cambio de escena, mediana | 20,05 ms | 20,01 ms |
| Cambio de escena, percentil 95 | 36,64 ms | 35,56 ms |
| RSS tras 200 cambios | 172,20 MiB | 167,30 MiB |
| RSS tras 400 cambios | 172,20 MiB | 167,30 MiB |

Las cifras son medianas de tres procesos por configuración. El recorrido hace dos viajes de ida y vuelta por las primeras 101 escenas de un libro con textos cortos. La memoria residente (RSS) incluye las páginas compartidas. PSS prorratea su coste. Con el [subrayado activo](performance/recorrido-v1.2.0.jsonl), el diccionario se carga al revisar el primer texto. En la [segunda serie](performance/sin-ortografia-v1.2.0.jsonl) se desactivó antes del arranque. Al desactivarlo con una historia abierta, el diccionario ya cargado sigue disponible para revisar con F3.

### Escritura y guardado

En una escena de 50 000 palabras, a cinco pulsaciones por segundo, la mediana desde la tecla hasta el primer cambio de la línea fue de **24,79 ms**. El percentil 95 fue de 61,17 ms y el proceso usó el 21,09 % de un núcleo, incluido el dibujo por software. Se hicieron diez pruebas de 36 pulsaciones y se verificó el texto guardado en todas.

Para dar una idea de la variación, el percentil 95 por proceso estuvo entre 37,97 y 77,35 ms. Con 36 pulsaciones corresponde a la segunda más lenta. Primero se calculan los percentiles de cada proceso y después la mediana de los diez resultados.

En las tres pruebas de [autoguardado](performance/inicio-v1.2.0.jsonl) se escribió sin pausa. La mediana fue de 50 letras guardadas mientras aún se tecleaba. La mediana hasta verificar las 60 letras fue de 508 ms desde la última tecla.

### Pegar y deshacer

| Texto pegado | Visible 1.1.1 | Visible 1.2.0 | Verificado 1.1.1 | Verificado 1.2.0 | Pico RSS 1.1.1 | Pico RSS 1.2.0 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 50 000 palabras | 48,84 ms | 60,90 ms | 67,43 ms | 75,31 ms | 178,69 MiB | 172,55 MiB |
| 500 000 palabras | 52,93 ms | 75,58 ms | 104,10 ms | 157,31 ms | 186,40 MiB | 182,22 MiB |
| 2 000 000 de palabras | 133,83 ms | 174,66 ms | 251,26 ms | 441,73 ms | 210,17 MiB | 206,36 MiB |
| 2 000 000 en un párrafo | 120,24 ms | 160,64 ms | 202,75 ms | 265,79 ms | 212,15 MiB | 206,21 MiB |

Cada fila compara diez procesos por versión. El reloj empieza en **Ctrl+V**. La primera medida termina cuando aparecen las letras en pantalla. La segunda incluye el guardado manual y la comparación del cuerpo completo en SQLite. El pico de memoria incluye el guardado. Salvo en la última fila, los párrafos tienen doce palabras. En los 80 pegados se verificó el contenido completo, se deshizo la operación y se comprobó el original.

Los resultados de [1.2.0](performance/editor-v1.2.0.jsonl) son de la compilación final. Los de 1.1.1 combinan [tres rondas](performance/studio-v1.1.1.jsonl) y [otras siete](performance/pegado-adicional-v1.1.1.jsonl) que se alternaron con una compilación preliminar de 1.2.0 ([primera serie](performance/studio-a9b203d.jsonl) y [ampliación](performance/pegado-adicional-a9b203d.jsonl)). En estas sesiones, la 1.2.0 tardó más en mostrar y guardar el primer pegado en los cuatro tamaños, y usó menos memoria. Las series se midieron en momentos distintos. Su diferencia no aísla el efecto del cambio de versión. El [ensayo de integridad](#integridad-del-pegado-en-120) documenta el problema de X11 que apareció durante el desarrollo.

### Memoria al repetir el pegado

Para comprobar el efecto del último ajuste se alternaron dos compilaciones de 1.2.0 que solo difieren en el hilo que atiende la cola de guardado. En cinco procesos por versión se pegó una vez un texto de dos millones de palabras. [Antes del cambio](performance/primer-pegado-a9b203d.jsonl) la mediana fue de 109,64 ms para ver el texto y 270,64 ms para verificar el guardado. [Después del cambio](performance/primer-pegado-v1.2.0.jsonl) fue de 124,43 y 248,54 ms respectivamente. La diferencia respecto de la tabla anterior ilustra la variación entre sesiones en este equipo compartido.

En otra serie, cada proceso recibió **21 pegados de dos millones de palabras** en párrafos de doce. Después de cada uno se guardó el texto completo, se verificó y se deshizo el cambio. Se alternaron tres procesos de cada compilación. Se comprobaron los 126 pegados.

| Lunita 1.2.0 | RSS al abrir | Visible, mediana | Percentil 95 | Hasta verificar, mediana | RSS final | Pico RSS |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [Antes del ajuste](performance/guardado-a9b203d.jsonl) | 164,84 MiB | 71,63 ms | 139,39 ms | 135,88 ms | 282,53 MiB | 282,53 MiB |
| [Con el ajuste](performance/guardado-v1.2.0.jsonl) | 166,00 MiB | 70,96 ms | 101,16 ms | 124,73 ms | 221,50 MiB | 221,50 MiB |

Al mantener la cola de SQLite en un mismo hilo por proyecto, la mediana al terminar bajó **61,03 MiB** en esta prueba. Los tiempos de la tabla se calculan sobre los veinte pegados siguientes al primero. La memoria final y el pico incluyen la última operación de deshacer. En una comprobación independiente de 15 aperturas de la historia de ejemplo, se revisaron los hilos y archivos abiertos en `/proc`. El hilo de guardado y los descriptores del proyecto se liberaron en cada regreso a Inicio.

### Revisar hasta la última palabra

El [ensayo de revisión](../scripts/measure_review.py) sitúa una única errata en la última palabra del proyecto. El cronómetro empieza al pulsar **F3** al principio de la escena o al elegir **Todo el manuscrito** en el panel de Ortografía. Se detiene cuando aparece la sugerencia «canción». La prueba aplica la sugerencia, comprueba el texto guardado y deshace el cambio. Después de cerrar, comprueba todas las escenas y la integridad de SQLite.

| Proyecto | Sugerencia visible | RSS antes | RSS al sugerir | Pico RSS |
| --- | ---: | ---: | ---: | ---: |
| 50 000 palabras en una escena | 135,16 ms | 166,05 MiB | 173,07 MiB | 173,07 MiB |
| 1 000 escenas de 1 000 palabras | 420,83 ms | 172,21 MiB | 172,53 MiB | 173,20 MiB |
| 2 000 000 de palabras en una escena | 296,83 ms | 180,68 MiB | 187,67 MiB | 187,67 MiB |

Son medianas de [tres procesos por caso](performance/revision-v1.2.0.jsonl). El pico se lee al aparecer la sugerencia e incluye el arranque. La prueba usa un vocabulario deliberadamente reducido y el diccionario ya está cargado. En una novela con mayor variedad de palabras puede aumentar el tiempo de revisión.

### Repetir las mediciones de 1.2.0

Las pruebas usaron [el código de la versión final](https://github.com/tuysh/Lunita-Studio/commit/bfb406fb243517052b27ebbb33a2f90c97308c9d), Rust 1.100.1, Debian 13 x86-64, cuatro núcleos virtuales compartidos, una pantalla Xvfb de 1 440 × 900 y Mesa llvmpipe 25.0.7. Los paquetes de GitHub se compilan por separado en Ubuntu 22.04. La [descripción de los ensayos](#qué-mide-cada-prueba) explica cómo interpretar las cifras. Cada proceso usa un proyecto y un directorio de usuario temporales.

Se respetaron los valores iniciales de cada versión. En la 1.2.0 se ve la barra de vistas y el Inspector empieza cerrado, con letra de 23 e interlineado de 1,5. En la 1.1.1 el Inspector se abre de entrada, con letra de 19 e interlineado de 1,65.

```sh
cargo build --release --locked
app=target/release/lunita-studio
export LUNITA_PRIVATE_XVFB=1 GPUI_X11_SCALE_FACTOR=1
pantalla_privada() {
  xvfb-run -a -s '-screen 0 1440x900x24' python3 "$@"
}
pantalla_privada scripts/measure_linux.py "$app" --runs 3 --idle 30 \
  --cases scenes-1000 > recorrido.jsonl
pantalla_privada scripts/measure_linux.py "$app" --runs 10 --idle 0 \
  --cases typing-5hz paste-12-50000 paste-12-500000 paste-12-2000000 \
  paste-2000000-2000000 > editor.jsonl
pantalla_privada scripts/measure_linux.py "$app" --runs 3 --idle 0 \
  --no-spelling --cases scenes-1000 > sin-ortografia.jsonl
pantalla_privada scripts/measure_review.py "$app" --runs 3 > revision.jsonl
pantalla_privada scripts/measure_linux.py "$app" --runs 3 --idle 0 \
  --cases home autosave > inicio.jsonl
python3 scripts/summarize_linux.py recorrido.jsonl editor.jsonl \
  sin-ortografia.jsonl revision.jsonl inicio.jsonl
```

Para aislar el cambio del guardado, sustituye `/ruta/anterior/lunita-studio` por la compilación de [a9b203d](https://github.com/tuysh/Lunita-Studio/commit/a9b203d1932638828dba22d7b48eb2fea73dac75) y usa archivos de salida nuevos.

```sh
pantalla_privada scripts/measure_linux.py "$app" --runs 5 --idle 0 \
  --compare /ruta/anterior/lunita-studio --comparison-output primero-anterior.jsonl \
  --cases paste-12-2000000 > primero.jsonl
pantalla_privada scripts/measure_linux.py "$app" --runs 3 --idle 0 \
  --compare /ruta/anterior/lunita-studio --comparison-output anterior.jsonl \
  --cases paste-warm-12-2000000 > guardado.jsonl
python3 scripts/summarize_linux.py primero-anterior.jsonl primero.jsonl anterior.jsonl guardado.jsonl
```

Para repetir los diez pegados de cada tamaño con [1.1.1](https://github.com/tuysh/Lunita-Studio/tree/v1.1.1), usa el comando que genera `editor.jsonl` con el ejecutable antiguo y un archivo de salida distinto. El script reconoce la disposición anterior del editor al consultar la versión.

## Lunita Studio 1.1.0

Con un manuscrito de **1 000 escenas**, Lunita usó **167,36 MiB** de memoria residente (RSS) al abrir y el **0,57 % de un núcleo** en reposo. Después de 400 cambios de escena, el proceso ocupaba 173,45 MiB.

| Al abrir | Primer contenido visible | RSS | PSS | CPU en reposo durante 30 s |
| --- | ---: | ---: | ---: | ---: |
| Inicio | 1,81 s | 178,54 MiB | 168,55 MiB | 0,50 % |
| 10 escenas | 1,40 s | 177,26 MiB | 167,27 MiB | 0,43 % |
| 1 000 escenas | 1,52 s | 167,36 MiB | 157,36 MiB | 0,57 % |
| 1 000 escenas y 64 MiB de datos sin abrir | 1,57 s | 166,39 MiB | 156,40 MiB | 0,73 % |

En el recorrido de Inicio al ejemplo y de vuelta, la quinta apertura de *La última marea* ocupó 188,43 MiB. Al regresar a Inicio se midieron 196,20 MiB. La memoria de las cachés permanece durante la sesión.

### Escribir y pegar

Al teclear cinco veces por segundo sobre una escena de 50 000 palabras, el proceso usó el 22,20 % de un núcleo, incluido el dibujo por software. La mediana desde la tecla hasta el cambio visible fue de 24 ms y el percentil 95 fue de 73 ms. En la prueba de escritura continua, el guardado automático ya había registrado 50 de las 60 letras antes de la pausa. Se verificaron las 60 a los 511 ms de la última tecla.

| Pegado en una escena corta | Texto visible | Guardado y verificado desde Ctrl+V | Pico de RSS |
| --- | ---: | ---: | ---: |
| 50 000 palabras, párrafos de 12 | 52 ms | 85 ms | 179,50 MiB |
| 50 000 palabras, párrafos de 100 | 58 ms | 102 ms | 177,83 MiB |
| 50 000 palabras en un párrafo | 47 ms | 64 ms | 177,30 MiB |
| 500 000 palabras, párrafos de 12 | 65 ms | 120 ms | 186,18 MiB |
| 500 000 palabras, párrafos de 12 con saltos CRLF | 61 ms | 144 ms | 186,67 MiB |
| 2 000 000 de palabras, párrafos de 12 | 142 ms | 333 ms | 210,14 MiB |

El texto más largo tenía 10 837 607 caracteres. En los **144 pegados** se comprobó el contenido completo en SQLite, se deshizo la operación y se verificó la recuperación del original. El mayor pico registrado fue de 211,45 MiB. La serie incluye dos casos de pegado repetido. En cada uno se hicieron 20 repeticiones por proceso después del primer pegado. Las medianas de los percentiles 50 y 95 de esas repeticiones fueron 26 y 57 ms con 50 000 palabras, y 42 y 64 ms con 500 000.

### Recorrer mil escenas

Cada proceso hizo 400 cambios de selección en dos viajes de ida y vuelta por las primeras 101 escenas. En Fichas y Esquema, esas 101 escenas tenían 50 000 palabras de prosa cada una. En Escribir se usó el proyecto de apertura con textos cortos. Los tiempos miden el cambio visible del texto en Escribir y de la sinopsis en el Inspector en las otras vistas.

| Vista | Mediana | Percentil 95 | RSS inicial | Tras 200 cambios | Tras 400 cambios |
| --- | ---: | ---: | ---: | ---: | ---: |
| Escribir | 20 ms | 36 ms | 167,36 MiB | 173,45 MiB | 173,45 MiB |
| Fichas | 20 ms | 40 ms | 174,57 MiB | 174,57 MiB | 174,57 MiB |
| Esquema | 20 ms | 33 ms | 175,81 MiB | 175,82 MiB | 175,82 MiB |

En los 2 400 cambios de selección de Fichas y Esquema, el máximo de lecturas lógicas por recorrido de 400 cambios fue de 0,00 MiB según `/proc/PID/io`, con dos decimales de precisión. Al volver a Escribir, se abrió una escena distinta, se editó y se verificó el guardado de su texto completo.

### Buscar y reemplazar en una escena

El [ensayo de reemplazo](../scripts/measure_replacement.py) escribe una consulta en **Ctrl+H** y pulsa **Reemplazar todo**. Cada diez palabras hay una coincidencia. La búsqueda literal cambia *Vera* por *Irene*. Con **Aa** y **Palabra completa** se cambia *faro* y se conservan *farol* y *FARO*. La expresión regular inserta *ya* entre dos grupos capturados.

| Búsqueda | Palabras | Cambios | Hasta ver las coincidencias | Clic hasta ver el resultado | RSS inicial | RSS al terminar |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Literal | 1 500 | 150 | 182 ms | 32 ms | 177,65 MiB | 179,09 MiB |
| Literal | 2 000 000 | 200 000 | 348 ms | 514 ms | 188,76 MiB | 199,63 MiB |
| Mayúsculas y palabra completa | 2 000 000 | 200 000 | 237 ms | 290 ms | 189,77 MiB | 217,03 MiB |
| Expresión regular con dos grupos | 2 000 000 | 200 000 | 358 ms | 390 ms | 190,16 MiB | 217,01 MiB |

Son medianas de [tres procesos por caso](performance/reemplazo-7c80cd4.jsonl) con la [compilación del buscador](https://github.com/tuysh/Lunita-Studio/commit/7c80cd4) y la escala al 100 %. El primer intervalo incluye la escritura de la consulta y la espera de 120 ms. El segundo termina cuando desaparecen los resaltados, antes de esperar al guardado. El consumo de memoria corresponde al proceso completo en esos instantes.

Cada proceso espera al guardado automático con el diálogo abierto y comprueba el texto íntegro de dos escenas, los recuentos de palabras y caracteres y el formato al principio y al final. Al salir del diálogo se pulsa **Ctrl+Z** una vez. Se vuelve a comprobar el original, se cierra la aplicación y se revisa la integridad de la base de datos.

### Comparar una instantánea

El [ensayo de comparación](../scripts/measure_comparison.py) cambia una palabra a mitad del texto. En la escena breve cambia también la frase final y comprueba que **Siguiente** revela esa segunda diferencia. El tiempo incluye la animación de apertura hasta detectar las marcas en ambos paneles. La última lectura se toma 550 ms después de pulsar Esc.

| Palabras | Párrafos | Marcas visibles | RSS en el historial | RSS al comparar | RSS al cerrar |
| --- | --- | ---: | ---: | ---: | ---: |
| 1 500 | Cortos | 355 ms | 175,98 MiB | 178,55 MiB | 178,55 MiB |
| 2 000 000 | Cortos | 441 ms | 191,12 MiB | 212,04 MiB | 192,05 MiB |
| 2 000 000 | Uno | 392 ms | 191,46 MiB | 213,16 MiB | 193,82 MiB |

Los [nueve registros](performance/comparacion-a7b0319.jsonl) corresponden a la [compilación del comparador](https://github.com/tuysh/Lunita-Studio/commit/a7b0319). Cada fila muestra las medianas de tres procesos. Se comprobaron el texto actual y el de la instantánea después de cancelar. Estos tiempos corresponden a revisiones localizadas. Una reescritura extensa puede mostrar las diferencias por bloques.

### Comparación intercalada con 1.0.0

Para reducir el efecto del orden, se alternaron los ejecutables locales de [1.0.0](performance/alternada-100.jsonl) y [1.1.0](performance/alternada-110.jsonl) durante ocho vueltas. Cada caso empezó en un proceso nuevo. Las cifras siguientes son las medianas de cada métrica. Los tiempos de pegado corresponden a párrafos de doce palabras. La escritura se midió en una escena de 50 000 palabras.

| Acción | 1.0.0 | 1.1.0 |
| --- | ---: | ---: |
| Escribir a 5 pulsaciones por segundo, p50 | 23,95 ms | 23,41 ms |
| Escribir a 5 pulsaciones por segundo, p95 | 52,73 ms | 55,56 ms |
| Pegar 500 000 palabras | 59 ms | 74 ms |
| Pegar 2 000 000 de palabras | 128 ms | 122 ms |
| Pegar y verificar en disco 2 000 000 de palabras | 278 ms | 315 ms |

En este ensayo la versión 1.1.0 tardó 15 ms más en mostrar el pegado de 500 000 palabras. Con dos millones mostró los primeros caracteres 6 ms antes y terminó de guardar y verificar el texto 37 ms después. El pico de RSS en este último caso fue de 210,24 MiB en la versión 1.0.0 y 210,75 MiB en la 1.1.0. Ambas usaron cerca del 20,26 % de un núcleo durante la escritura con renderizado por software.

El tiempo de pegado se mide hasta ver los primeros caracteres. La última fila incluye además guardar y comprobar el texto completo desde la misma pulsación de Ctrl+V. Se verificaron todos los caracteres y la operación de deshacer. Esta serie y la serie general se ejecutaron en momentos distintos sobre CPU compartida. Las diferencias observadas en este equipo pueden variar con la carga y el controlador gráfico.

### Reproducir la medición de 1.1.0

Los [51 registros](performance/studio-v1.1.0.jsonl) corresponden a 17 casos con tres procesos independientes por caso. Las tablas muestran la mediana de cada métrica, incluidos los percentiles y picos de cada proceso. Se compiló el [código de la aplicación](https://github.com/tuysh/Lunita-Studio/commit/dd2e226) con Rust 1.100.1 en Debian 13 x86-64. Se usaron cuatro núcleos compartidos, Xvfb de 1440 × 900 y renderizado por software con Mesa lavapipe. Durante parte de esta serie también se compilaron y probaron ajustes de la interfaz. Los tiempos dependen de la carga y el controlador gráfico. Los paquetes publicados se compilan por separado en Ubuntu.

```sh
cargo build --release --locked
LUNITA_PRIVATE_XVFB=1 xvfb-run -a -s '-screen 0 1440x900x24' \
  python3 scripts/measure_linux.py target/release/lunita-studio --runs 3 --idle 30 \
  --cases autosave paste-12-50000 paste-100-50000 paste-50000-50000 \
  paste-12-500000 typing scenes-10 scenes-1000 scenes-1000-blob home typing-5hz \
  paste-crlf-12-500000 paste-12-2000000 paste-warm-12-50000 paste-warm-12-500000 \
  cards-1000 outline-1000 > mediciones.jsonl
python3 scripts/summarize_linux.py mediciones.jsonl
```

### Repetir las pruebas adicionales

Para repetir los ensayos de instantáneas y reemplazo, usa la misma pantalla virtual, con la aplicación recién compilada. Cada proceso recibe su propio proyecto temporal. Estos comandos automatizan el teclado y el puntero dentro de la pantalla virtual.

```sh
LUNITA_PRIVATE_XVFB=1 xvfb-run -a -s '-screen 0 1440x900x24' \
  python3 scripts/measure_comparison.py target/release/lunita-studio --runs 3 > comparar.jsonl
LUNITA_PRIVATE_XVFB=1 xvfb-run -a -s '-screen 0 1440x900x24' \
  python3 scripts/measure_replacement.py target/release/lunita-studio --runs 3 > reemplazar.jsonl
```

Para la [comparación de dos compilaciones](#comparar-dos-compilaciones), proporciona las rutas locales de ambas versiones. Este ejemplo usa ocho vueltas y comienza por la 1.1.0. Usa dos archivos de resultados nuevos.

```sh
LUNITA_PRIVATE_XVFB=1 xvfb-run -a -s '-screen 0 1440x900x24' \
  python3 scripts/measure_linux.py /ruta/1.1.0/lunita-studio \
  --compare /ruta/1.0.0/lunita-studio --comparison-output alternada-100.jsonl \
  --runs 8 --cases paste-12-2000000 typing-5hz paste-12-500000 > alternada-110.jsonl
python3 scripts/summarize_linux.py alternada-100.jsonl alternada-110.jsonl
```

## Lunita Studio 1.0.0

En un proyecto con 1 000 escenas, Lunita usó **179,41 MiB de RAM** (RSS) y **0,33 % de un núcleo** en reposo. Tras 400 cambios de escena, el proceso marcó 179,53 MiB. Con cinco pulsaciones por segundo en una escena de 50 000 palabras usó un 14,43 % de un núcleo, incluido el dibujo por software. La mediana desde la tecla hasta el cambio visible fue de 21 ms y el percentil 95 fue de 45 ms.

| Al abrir | Primer contenido visible | RSS | PSS | CPU en reposo durante 30 s |
| --- | ---: | ---: | ---: | ---: |
| Inicio | 1,52 s | 180,38 MiB | 170,33 MiB | 0,43 % |
| 10 escenas | 1,25 s | 176,59 MiB | 166,54 MiB | 0,40 % |
| 1 000 escenas | 1,22 s | 179,41 MiB | 169,35 MiB | 0,33 % |
| 1 000 escenas y 64 MiB de datos sin abrir | 1,36 s | 180,60 MiB | 170,54 MiB | 0,43 % |

En otro recorrido, al abrir el ejemplo y volver a Inicio cinco veces el proceso llegó a 197,38 MiB. El ejemplo abierto por quinta vez usó 189,61 MiB. Las cachés de la sesión afectan al consumo.

| Pegado en una escena corta | Primer texto visible | Guardado y comprobado desde Ctrl+V | Mediana del pico de RSS |
| --- | ---: | ---: | ---: |
| 50 000 palabras, párrafos de 12 | 35 ms | 49 ms | 179,28 MiB |
| 50 000 palabras en un solo párrafo | 87 ms | 105 ms | 178,68 MiB |
| 500 000 palabras, párrafos de 12 | 55 ms | 98 ms | 188,39 MiB |
| 2 000 000 de palabras, párrafos de 12 | 108 ms | 213 ms | 210,89 MiB |

La muestra más grande contiene 10 837 607 caracteres. El mayor pico observado en los 144 pegados fue de 212,77 MiB. Para cada uno se comparó el texto guardado con el contenido esperado, se deshizo la operación y se comprobó la recuperación del original. En las series de 20 repeticiones tras el primer pegado, el p50 y el p95 hasta ver el texto fueron 20 y 49 ms con 50 000 palabras y 29 y 43 ms con 500 000. La prueba de escritura ininterrumpida guardó 50 o 51 de las 60 teclas antes de la pausa final. Tras la última tecla, el archivo completo se verificó en 512 ms de mediana.

### Cómo repetir esta serie

Los [45 registros](performance/studio-v1.0.0.jsonl) corresponden a 15 casos con tres procesos por caso. Se muestra la mediana de los tres procesos para cada métrica, incluidos los percentiles por proceso. Se utilizó la [versión 1.0.0 del código de la aplicación](https://github.com/tuysh/Lunita-Studio/commit/8d5a497) compilada localmente con Rust 1.100.1 en Debian 13 x86-64 y un límite de cuatro núcleos. La pantalla fue Xvfb de 1440 × 900 con Mesa lavapipe. Otras tareas compartieron la máquina durante parte de la prueba. Estos resultados dependen del controlador y de la carga del equipo. Los paquetes de GitHub se compilan por separado en Ubuntu.

```sh
cargo build --release --locked
LUNITA_PRIVATE_XVFB=1 xvfb-run -a -s '-screen 0 1440x900x24' \
  python3 scripts/measure_linux.py target/release/lunita-studio --runs 3 --idle 30 \
  --cases autosave paste-12-50000 paste-100-50000 paste-50000-50000 \
  paste-12-500000 typing scenes-10 scenes-1000 scenes-1000-blob home typing-5hz \
  paste-crlf-12-500000 paste-12-2000000 paste-warm-12-50000 paste-warm-12-500000 \
  > mediciones.jsonl
python3 scripts/summarize_linux.py mediciones.jsonl
```

### Pruebas del AppImage

En la [serie local de 18 procesos](performance/appimage-local-v1.0.0.jsonl), el AppImage compilado en Debian 13 con el [cambio de compatibilidad gráfica](https://github.com/tuysh/Lunita-Studio/commit/ae70cfb) se ejecutó con `APPIMAGE_EXTRACT_AND_RUN=1`. El lanzador ocupó 1,08 MiB de RSS mediano, aparte de la ventana. El proceso de la ventana usó 180,02 MiB en Inicio y 181,72 MiB con 1 000 escenas. Al pegar dos millones de palabras en párrafos de 12, el pico mediano fue de 211,97 MiB. Los tiempos de presentación variaron entre series, incluso en la misma máquina.

En [tres pruebas individuales](performance/appimage-stress-v1.0.0.jsonl) se comprobó el guardado y se deshizo el pegado de dos millones de palabras en un solo párrafo, de medio millón de párrafos de una palabra y de dos millones de palabras con finales de línea de Windows.

La [prueba de escritura tras pegar](../scripts/smoke_paste.py) envía seis letras con una separación de 8 ms desde Ctrl+V. Se guarda de inmediato, se comprueba el contenido, se cierra la aplicación y se vuelve a abrir el archivo por su ruta. Se añaden 36 letras al inicio y se cierra con ediciones pendientes. La prueba compara el texto completo y comprueba la integridad de SQLite. En los [tres casos](performance/escritura-tras-pegar-v1.0.0.txt) se conservaron todas las pulsaciones.

```sh
app=dist/v1.0.0/Lunita-Studio-1.0.0-x86_64.AppImage
export APPIMAGE_EXTRACT_AND_RUN=1 LUNITA_PRIVATE_XVFB=1
xvfb-run -a -s '-screen 0 1440x900x24' python3 scripts/measure_linux.py "$app" \
  --runs 3 --idle 30 --cases home scenes-1000 typing-5hz \
  paste-12-50000 paste-12-500000 paste-12-2000000 > appimage.jsonl
xvfb-run -a -s '-screen 0 1440x900x24' python3 scripts/measure_linux.py "$app" \
  --runs 1 --idle 0 --cases paste-2000000-2000000 paste-1-500000 paste-crlf-100-2000000
xvfb-run -a -s '-screen 0 1440x900x24' python3 scripts/smoke_paste.py "$app"
```

## Qué mide cada prueba

La prueba de integración ejecuta un proceso nuevo de Lunita por caso y repetición, con su propio proyecto y configuración temporales. Requiere Xvfb, xauth, xdotool, xclip, libX11, libXtst, Python 3.10 o superior y Vulkan. La prueba gráfica de paquetes y el caso `x11-transfer` necesitan también `python3-xlib`. En Linux sin GPU, Mesa proporciona lavapipe.

Usa siempre una pantalla virtual privada. La prueba introduce pulsaciones y modifica su portapapeles.

```sh
cargo build --release --locked
LUNITA_PRIVATE_XVFB=1 xvfb-run -a -s '-screen 0 1440x900x24' \
  python3 scripts/measure_linux.py target/release/lunita-studio \
  --runs 3 --idle 30 > mediciones.jsonl
```

Puedes limitar los casos con `--cases paste-12-50000 paste-100-50000 paste-50000-50000`. Cada sufijo indica palabras por párrafo y palabras totales. El caso `paste-12-500000` comprueba un pegado diez veces mayor. Se usa el mismo patrón de 50 000 palabras y 264 530 caracteres que en las mediciones anteriores de OpenWriting.

- **Pegado**. XTest envía Ctrl+V y se muestrea una zona vacía del editor hasta que aparecen píxeles de texto. Luego se guarda, se lee el cuerpo en SQLite y se compara con el texto completo más el contenido previo. Se deshace, se guarda de nuevo y se verifica el original.
- **Escritura**. Se insertan 36 letras en una escena de 50 000 palabras y se comprueba su persistencia. Se informa el tiempo desde la tecla hasta el primer cambio en el renglón. El caso `typing` espera otros 18 ms tras cada cambio. El caso `typing-5hz` inicia una pulsación cada 200 ms. La CPU al teclear abarca los 36 intervalos e incluye el dibujado en software del proceso, hasta justo antes de guardar.
- **Reposo y escritura con autoguardado**. El caso `writing` espera 2,7 s desde que aparece el texto, mide la CPU durante `--idle` segundos y registra la RAM al terminar el reposo. Después escribe una frase de 62 caracteres a cinco pulsaciones por segundo en la misma escena de 50 000 palabras. Muestra la mediana de 12 lecturas de RAM realizadas 100 ms después de cada quinta tecla. La CPU incluye el autoguardado intermedio. Se comprueban en SQLite tanto el prefijo guardado mientras se escribía como el texto final completo.
- **Navegación**. Se recorre el manuscrito dos veces, hasta 100 escenas hacia delante y otras tantas hacia atrás en cada vuelta. La sonda observa el número de escena impreso en la primera línea del texto. El caso `scenes-1000-blob` añade 64 MiB de datos inertes en una tabla ajena al formato para detectar lecturas del archivo completo. Es una prueba de E/S, sin decodificación de adjuntos.
- **Inicio**. Se mide desde la creación del proceso hasta el primer texto del cuerpo, incluido el ajuste de la ventana a 1440 × 900. El caso `home` mide la primera ilustración en su lugar y observa el reposo antes de abrir el ejemplo. La primera ejecución puede aprovechar la caché del sistema. La prueba no vacía la caché del kernel.
- **Memoria y CPU**. Las cifras en MiB proceden de `/proc/PID/status` y `smaps_rollup`. RSS incluye páginas compartidas, PSS prorratea su coste y el pico es VmHWM. El coste de CPU se calcula respecto a un único núcleo a partir de utime y stime durante el intervalo indicado. Se mide el proceso que posee la ventana. Si el AppImage crea un proceso aparte para lanzarla, su memoria se registra por separado en `launcher`. Ni el servidor X ni la memoria de una GPU externa forman parte de esos contadores.

Xvfb ayuda a detectar regresiones en el mismo entorno. La lectura de píxeles tiene su propio coste. Estos datos no predicen la latencia de un monitor o de una GPU física. Las zonas de observación dependen de la disposición inicial del editor. Si cambia la interfaz, comprueba las coordenadas antes de comparar.

## Núcleo de texto

```sh
cargo run --release --locked -p lunita-domain --example latency
```

Este ensayo separa la inserción y la escritura en memoria del trabajo del sistema gráfico, el portapapeles y el almacenamiento. Muestra los percentiles 50 y 95 de las muestras individuales.

## Búsqueda y revisión de escenas largas

El [ensayo del motor de texto](../crates/storage/examples/measure_text.rs) crea un proyecto temporal de 1 960 000 palabras en una escena de 9,8 MB. Se comparó `e749de4` con la versión que busca directamente en la fila de SQLite y recorre por bloques el texto en memoria. Ambas compilaciones usaron el mismo programa de medición con Rust 1.100.1 en Linux x86-64. Para repetir la prueba en la versión anterior, copia el ejemplo en la misma ruta antes de compilar.

```sh
cargo run --release --locked -p lunita-storage --example measure_text
```

Las tres búsquedas literales recorren la escena completa. Buscan «puerta» en un texto que contiene «puerto». El reemplazo cambia «puerto» por «muelle» en 140 000 lugares. La comparación detecta un párrafo añadido al principio y recorre el resto del texto para comprobar que coincide.

| Operación | CPU anterior | CPU actual | Pico RSS anterior | Pico RSS actual |
| --- | ---: | ---: | ---: | ---: |
| Buscar en el proyecto guardado | 270,50 ms | 63,64 ms | 33,28 MiB | 24,10 MiB |
| Buscar en el proyecto con cambios pendientes | 211,58 ms | 147,73 ms | 31,72 MiB | 23,85 MiB |
| Buscar en la escena | 293,93 ms | 62,40 ms | 23,73 MiB | 23,78 MiB |
| Buscar y reemplazar todo | 859,91 ms | 271,06 ms | 25,38 MiB | 25,32 MiB |
| Comparar con la versión anterior | 155,98 ms | 76,81 ms | 23,78 MiB | 23,80 MiB |

Cada cifra es la mediana de [cinco procesos por caso y versión](performance/busqueda-e749de4.jsonl). Se alternó el orden de las dos compilaciones en cada ronda. La CPU es el tiempo medio del hilo por operación en cinco repeticiones, leído de `/proc/thread-self/schedstat`. El pico de memoria residente (`VmHWM`) incluye abrir la historia. El tiempo de CPU varió entre rondas en el equipo compartido. Por ejemplo, la búsqueda en el proyecto guardado pasó de 200–296 ms a 44–75 ms. La prueba se ejecuta sin interfaz y excluye la espera del buscador, el dibujo, la ortografía y el guardado del reemplazo. Las expresiones regulares sobre texto pendiente de guardar todavía necesitan una copia continua de la escena.

## Inicio y consumo de la ilustración

```sh
LUNITA_PRIVATE_XVFB=1 xvfb-run -a -s '-screen 0 1440x900x24' \
  python3 scripts/measure_linux.py target/release/lunita-studio --cases home --runs 3
```

En este recorrido se abre Inicio sin proyectos, se elige el ejemplo con Ctrl+E y se regresa con Ctrl+Mayús+W. Se repite cinco veces en cada proceso. La sonda busca el contraste entre luna y cielo, luego los primeros glifos de la escena, y deja estabilizar la ventana antes de cada lectura. La métrica de regreso incluye el coste de lanzar xdotool.

Se compararon dos compilaciones release en la misma máquina Linux x86-64, con Xvfb de 1440 × 900 a 24 bits y Mesa lavapipe. Cada valor es la mediana de tres procesos. El ejecutable [0be3b6c](https://github.com/tuysh/Lunita-Studio/commit/0be3b6c) usaba siempre la imagen de 1024 × 1536. Ahora el empaquetado genera una textura de 672 × 1008 y la vista elige según el tamaño físico que necesita. La imagen se libera al entrar en el editor.

| Momento | [Original](performance/home-original.jsonl) | [Con dos resoluciones](performance/home-scaled.jsonl) |
| --- | ---: | ---: |
| Primera ilustración visible | 1453 ms | 1343 ms |
| RSS de Inicio al abrir | 196,05 MiB | 182,39 MiB |
| RSS de la primera visita al editor | 198,39 MiB | 191,43 MiB |
| RSS de la quinta visita al editor | 204,67 MiB | 196,47 MiB |
| PSS de la quinta visita al editor | 194,62 MiB | 186,43 MiB |
| RSS al volver a Inicio por quinta vez | 228,35 MiB | 204,25 MiB |

La mejora de memoria resultó más consistente que la de tiempo. La mediana de la quinta apertura del ejemplo fue de 26,72 ms y 61,67 ms respectivamente. Hay variabilidad entre visitas, con muestras de decenas de milisegundos. No se deduce una mejora general de latencia. La visita directa a un archivo salta Inicio y se mide por separado.

## Coste de las nuevas vistas

Se compararon dos ejecutables `release` de Lunita Studio en la misma sesión Linux x86-64 con Xvfb 1440 × 900, Mesa lavapipe, un límite de cuatro núcleos de CPU y el mismo generador de muestras. Se inició un proceso por caso tres veces. Los valores son medianas. Para los percentiles se calcula primero el p50 o p95 de cada proceso y después la mediana de los tres resultados.

La compilación [39f85f3](https://github.com/tuysh/Lunita-Studio/commit/39f85f3) ya permitía escribir y guardar. La [9ffe4f7](https://github.com/tuysh/Lunita-Studio/commit/9ffe4f7) añadió Inicio, búsqueda, modo dividido, escritura continua, atajos configurables e importación. Las pruebas de navegación abren un proyecto por ruta, con los dos paneles laterales visibles y un único editor. Las vistas adicionales se miden por separado cuando se activan.

| Métrica con 1 000 escenas | [39f85f3](performance/studio-39f85f3.jsonl) | [9ffe4f7](performance/studio-9ffe4f7.jsonl) |
| --- | ---: | ---: |
| Primer texto visible | 1 271 ms | 1 202 ms |
| RSS estabilizado | 185,52 MiB | 187,81 MiB |
| PSS estabilizado | 175,47 MiB | 177,77 MiB |
| CPU en reposo durante 30 s, un núcleo | 0,467 % | 0,333 % |
| RSS tras 200 cambios | 185,62 MiB | 187,93 MiB |
| RSS tras 400 cambios | 185,62 MiB | 187,93 MiB |
| Cambio de escena, p50 | 19,83 ms | 19,89 ms |
| Cambio de escena, p95 | 27,62 ms | 29,81 ms |

Con 10 escenas el segundo ejecutable usó 182,29 MiB de RSS. Con 1 000 y 64 MiB de datos adicionales sin abrir usó 185,30 MiB. En Inicio usó 183,50 MiB, al entrar por primera vez al ejemplo 190,86 MiB y en la quinta visita al ejemplo 194,75 MiB. El quinto regreso a Inicio marcó 202,51 MiB. El proceso conserva cachés y recursos gráficos entre visitas.

| Tiempo hasta observar el texto | 39f85f3 | 9ffe4f7 |
| --- | ---: | ---: |
| Escribir en una escena de 50 000 palabras, p50 | 13,67 ms | 14,01 ms |
| Escribir en una escena de 50 000 palabras, p95 | 20,67 ms | 30,77 ms |
| Pegar 50 000 palabras, párrafos de 12 | 32,80 ms | 42,46 ms |
| Pegar 50 000 palabras, párrafos de 100 | 23,86 ms | 46,59 ms |
| Pegar 50 000 palabras en un párrafo | 32,84 ms | 23,93 ms |
| Pegar 500 000 palabras, párrafos de 12 | 54,08 ms | 72,55 ms |

La segunda compilación usó unos 2,3 MiB más al abrir 1 000 escenas. Se observaron regresiones en varias latencias y mucha variación entre procesos. Hubo otras tareas de desarrollo en la máquina durante parte del ensayo. Esta serie orienta dónde investigar. Las comparaciones específicas de pegado usan ejecuciones intercaladas y una medición adicional de memoria antes de guardar.

## Comparar dos compilaciones

El siguiente ejemplo alterna los ejecutables invirtiendo su orden en cada vuelta. Usa nombres de salida nuevos. Las dos rutas de ejecutable deben señalar compilaciones locales. La variante `paste-crlf` usa saltos de línea de Windows. Se comprueba el resultado normalizado y su reversión.

```sh
LUNITA_PRIVATE_XVFB=1 xvfb-run -a -s '-screen 0 1440x900x24' \
  python3 scripts/measure_linux.py /ruta/base/lunita-studio \
  --compare /ruta/cambio/lunita-studio --comparison-output cambio.jsonl \
  --runs 5 --idle 0 --cases paste-12-50000 paste-12-500000 \
  paste-crlf-12-500000 paste-12-2000000 > base.jsonl
python3 scripts/summarize_linux.py base.jsonl cambio.jsonl
```

`paste_peak` es el incremento del máximo de RSS del proceso entre el instante previo al pegado y el primer texto visible. Si el arranque ya produjo un máximo superior, el incremento puede ser cero. `extra_rss` es la diferencia de memoria residente entre la situación inicial y medio segundo después de guardar. El tiempo hasta verificar la persistencia incluye la lectura adicional de `/proc` y la comprobación externa de SQLite.

## Coste de pegar desde otra aplicación

Se alternaron [9ffe4f7](performance/clipboard-9ffe4f7.jsonl) y [44cd610](performance/clipboard-44cd610.jsonl). El segundo ejecutable reutiliza la cadena recibida del portapapeles. Cuando encuentra saltos de línea de Windows, los normaliza sobre esa misma cadena. En las cinco vueltas con proyectos nuevos se verificó el contenido guardado y el resultado de deshacer en cada caso.

| Palabras y salto | Δ pico al pegar, antes y después (MiB) | Δ RSS al guardar, antes y después (MiB) | Tiempo visible, antes y después (ms) |
| --- | ---: | ---: | ---: |
| 50 000 LF | 0,75 → 0,75 | 2,18 → 2,18 | 50,24 → 67,87 |
| 500 000 LF | 7,50 → 4,86 | 12,44 → 12,43 | 50,91 → 33,54 |
| 500 000 CRLF | 9,27 → 5,05 | 16,31 → 12,43 | 38,16 → 41,03 |
| 2 000 000 LF | 23,84 → 20,67 | 44,59 → 44,58 | 95,23 → 83,11 |

Los valores son medianas. Se redujo el pico de memoria en los pegados grandes. La latencia del primer pegado varió mucho. Con 50 000 palabras la primera versión tardó entre 22,68 y 143,13 ms, y la segunda entre 23,66 y 87,80 ms. Cinco inicios por versión son insuficientes para concluir que haya una mejora o regresión de velocidad general.

La escritura en disco sigue siendo relevante en el caso extremo de dos millones de palabras en una sola escena. Se probó reservar una columna de texto y escribir fragmentos de 64 KiB en la misma transacción de SQLite. La diferencia de RSS al guardar pasó de 44,58 a 44,64 MiB en cinco ejecuciones intercaladas. Se descartó esa variante por su complejidad y se conservó una [prueba de integridad](../crates/storage/tests/files.rs) con texto Unicode largo, formato, edición e instantáneas.

## Repetir la operación dentro de una sesión

```sh
LUNITA_PRIVATE_XVFB=1 xvfb-run -a -s '-screen 0 1440x900x24' \
  python3 scripts/measure_linux.py target/release/lunita-studio \
  --runs 3 --idle 0 --cases paste-warm-12-50000 paste-warm-12-500000 > sesion.jsonl
python3 scripts/summarize_linux.py sesion.jsonl
```

Cada proceso hace un pegado inicial y otros veinte en el mismo documento. Todos parten del texto «Original.» y usan un nuevo propietario del portapapeles. Se comprueba el contenido completo en disco después del pegado y después de deshacer. También se espera a que el área de medición vuelva a quedar en blanco. El documento, el historial y las cachés de la ventana siguen activos durante la sesión. Los percentiles excluyen el primer pegado. Cada celda resume tres procesos con la mediana.

| Palabras | Compilación | Primer pegado (ms) | p50 (ms) | p95 (ms) | Hasta verificar en disco, p50 (ms) | RSS final (MiB) | Pico del proceso (MiB) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 50 000 | [9ffe4f7](performance/session-9ffe4f7.jsonl) | 24,99 | 18,51 | 30,16 | 33,28 | 188,93 | 188,93 |
| 50 000 | [44cd610](performance/session-44cd610.jsonl) | 50,27 | 20,93 | 34,63 | 34,20 | 188,95 | 188,95 |
| 500 000 | 9ffe4f7 | 55,90 | 27,61 | 44,44 | 51,15 | 196,17 | 211,39 |
| 500 000 | 44cd610 | 39,31 | 25,89 | 42,41 | 47,29 | 199,51 | 206,77 |

Se verificaron 252 ciclos entre los dos ejecutables y los dos tamaños. En la segunda versión, el p50 de 50 000 palabras aumentó 2,42 ms y el de 500 000 bajó 1,72 ms. El máximo de RSS de la sesión de 500 000 palabras bajó 4,62 MiB, aunque el RSS al final subió 3,34 MiB. El último paso se conserva para poder rehacerlo. Durante estos veinte ciclos la memoria no creció en proporción al número de pegados. Esta prueba no descarta fugas en sesiones más largas.

## Guardar escenas de gran tamaño

La primera prueba de escritura por fragmentos aún pedía a SQLite que conservase la fila nueva completa para actualizar la anterior mediante `ON CONFLICT DO UPDATE`. Una [segunda variante](https://github.com/tuysh/Lunita-Studio/commit/4063fca) sustituye únicamente la fila de texto. Reserva el número de bytes UTF-8, abre la columna dentro de la misma transacción y la rellena en bloques de 64 KiB. Se aplica a escenas e instantáneas de al menos 256 KiB. La columna sigue siendo de tipo `TEXT` en el formato 1.

Se repitieron las cinco rondas intercaladas con [44cd610](performance/save-44cd610.jsonl) y [4063fca](performance/save-4063fca.jsonl). Estas compilaciones difieren en el guardado, que empieza después de medir el tiempo hasta ver el texto. Los tiempos de verificación también incluyen el pegado y la lectura externa.

| Tamaño | Δ RSS al guardar (MiB) | Pico total de RSS (MiB) | Hasta verificar (ms) |
| --- | ---: | ---: | ---: |
| 50 000 LF | 2,13 → 1,98 | 186,40 → 186,40 | 47,30 → 57,06 |
| 500 000 LF | 12,49 → 9,92 | 197,93 → 193,77 | 71,62 → 84,13 |
| 500 000 CRLF | 12,44 → 9,87 | 196,28 → 193,38 | 92,60 → 63,38 |
| 2 000 000 LF | 44,58 → 34,30 | 229,88 → 217,55 | 224,47 → 196,88 |

El ahorro de memoria adicional al guardar fue del 21 % con 500 000 palabras y del 23 % con dos millones. El tiempo hasta verificar subió en dos casos y bajó en otros dos. Se mantuvo la variante por el ahorro de memoria. Una prueba adicional fuerza un fallo al final del lote, comprueba que tanto el texto como las instantáneas anteriores sobreviven y verifica el reintento tras volver a abrir el archivo.

## Elegir un perfil de compilación

Se probaron dos compilaciones del mismo código [d93e0ba](https://github.com/tuysh/Lunita-Studio/commit/d93e0ba) con Rust 1.100.1. En esta comparación solo cambia `opt-level`. El ejecutable incluye las fuentes y la ilustración. Con los iconos de los controles y los adicionales que usa Lunita, el binario de nivel 3 pesó 54 525 848 bytes. La versión anterior, que incluía el catálogo de iconos completo, pesaba 55 548 056 bytes.

| Mediana de tres procesos | [Nivel 3](performance/profile-speed-d93e0ba.jsonl) | [Nivel s](performance/profile-small-d93e0ba.jsonl) |
| --- | ---: | ---: |
| Tamaño sin comprimir | 52,0 MiB | 42,9 MiB |
| RSS al mostrar Inicio | 183,45 MiB | 172,48 MiB |
| RSS al abrir 10 escenas | 184,98 MiB | 179,50 MiB |
| RSS al abrir una escena de 50 000 palabras | 186,78 MiB | 180,19 MiB |
| Aparición de la primera ilustración | 1 317 ms | 1 414 ms |
| Escribir una letra, p50 | 14,08 ms | 14,01 ms |
| Cambiar de escena, p50 | 19,85 ms | 19,79 ms |
| Primer pegado de 50 000 palabras, párrafos de 12 | 34,10 ms | 36,21 ms |

El [ensayo sin interfaz](performance/latency-speed-vs-small.txt) mostró que optimizar todo para tamaño ralentizaba la inserción de 500 000 palabras de 5,19 a 6,54 ms. Por eso se ensayó un perfil mixto. Mantiene el nivel 3 en el dominio, la aplicación, Ropey y sus índices de texto. Los demás paquetes usan el nivel `s`.

En la [comparación intercalada del núcleo](performance/latency-speed-vs-mixed.txt) la mediana de los tres p50 fue de 5,37 ms con el nivel 3 y 5,17 ms con el perfil mixto. Para una letra en mitad de ese texto se obtuvieron 0,74 y 0,73 µs. Los datos sustentan conservar el rendimiento del núcleo con la combinación elegida. La variación entre ejecuciones impide atribuirle una ventaja de velocidad. Una de las tres rondas del perfil mixto tuvo un p95 de 55,47 ms para 500 000 palabras. Conservamos el dato en el registro y distinguimos estas mediciones de las pruebas de pegado en la ventana.

Para comparar el perfil mixto del repositorio con el nivel 3 en todo el programa se pueden generar dos binarios en carpetas independientes.

```sh
CARGO_TARGET_DIR=target/mixto cargo build --release --locked
CARGO_TARGET_DIR=target/velocidad CARGO_PROFILE_RELEASE_OPT_LEVEL=3 cargo build --release --locked
```

## Selección de escenas en Fichas y Esquema

Se compararon [d93e0ba](performance/planning-d93e0ba.jsonl) y [d1dcefe](performance/planning-d1dcefe.jsonl) al mismo nivel de optimización 3. Cada proceso abre un proyecto de 1 000 escenas. Las primeras 101 contienen 50 000 palabras de muestra cada una y las demás, 120. Se entra en una vista de planificación, se avanza 100 veces y se retrocede otras 100. Se repite la vuelta en la misma ventana. El Inspector muestra el número de escena en la sinopsis. Se verifica el regreso al origen y, al volver a Escribir en otra escena, que una edición queda guardada en el cuerpo correcto. Pasaron las doce ejecuciones.

| Mediana de tres procesos por vista | Esquema antes | Esquema después | Fichas antes | Fichas después |
| --- | ---: | ---: | ---: | ---: |
| Lecturas lógicas en 400 selecciones (MiB) | 78,29 | < 0,01 | 78,29 | < 0,01 |
| RSS al entrar en la vista (MiB) | 188,64 | 189,02 | 188,41 | 188,57 |
| RSS tras las 400 selecciones (MiB) | 198,67 | 189,03 | 198,83 | 188,99 |
| Tiempo hasta el cambio en el Inspector, p50 (ms) | 19,86 | 19,83 | 19,89 | 19,91 |
| Tiempo hasta el cambio en el Inspector, p95 (ms) | 31,42 | 25,15 | 33,85 | 32,11 |

La columna `rchar` de `/proc/PID/io` suma bytes solicitados al sistema, incluidas lecturas satisfechas por caché y otros descriptores del proceso. El informe redondea a dos decimales de MiB. El cambio reduce la memoria necesaria para recorrer las fichas y evita pedir los cuerpos al almacén. La latencia mediana de selección se mantiene alrededor de 20 ms.

```sh
LUNITA_PRIVATE_XVFB=1 xvfb-run -a -s '-screen 0 1440x900x24' \
  python3 scripts/measure_linux.py target/release/lunita-studio \
  --runs 3 --idle 0 --cases outline-1000 cards-1000 > plan.jsonl
python3 scripts/summarize_linux.py plan.jsonl
```

## Reemplazar una selección muy grande

Medimos el tiempo de `Draft::insert` sobre texto ya seleccionado, con una versión anterior del documento disponible para deshacer. El ensayo incluye crear el paso de historial y actualizar los recuentos. Quedan fuera el portapapeles, la presentación, el guardado y el tiempo de deshacer. Tras cada inserción se comprueban las palabras y, después de deshacer, la selección y el recuento original.

```sh
cargo run --release --locked -p lunita-domain --example latency -- --replace
```

Se ejecutaron tres rondas intercaladas con el mismo perfil mixto de Rust 1.100.1 y 31 muestras por operación. La tabla presenta la mediana de los p50 en milisegundos del [registro completo](performance/selection-2eeabdd-a6053cb.txt).

| Selección y sustitución | [2eeabdd](https://github.com/tuysh/Lunita-Studio/commit/2eeabdd) | [a6053cb](https://github.com/tuysh/Lunita-Studio/commit/a6053cb) |
| --- | ---: | ---: |
| 50 000 palabras por otras 50 000 | 1,789 | 0,511 |
| 500 000 palabras por otras 500 000 | 17,930 | 5,290 |
| 2 000 000 de palabras por otras 2 000 000 | 73,159 | 22,228 |
| Todo el texto de 2 000 000 de palabras por «mar» | 50,970 | < 0,001 |
| El mismo texto por «mar» conservando 100 caracteres a cada lado | 51,946 | 0,005 |

El cambio aprovecha el recuento total de cada documento y recorre la parte más corta, la selección o los extremos que quedan fuera. Se corrige el inicio de una palabra partida por la selección. En el pie de la ventana, seleccionar todo permite consultar la cifra de inmediato. Cuando ambos lados superan los 8 192 caracteres se calcula en segundo plano tras 75 ms de pausa. Solo se muestra el resultado si coinciden la escena, su revisión y el intervalo.

## Primera medición con el perfil mixto

El [registro de 321a8cb](performance/studio-321a8cb.jsonl) contiene 42 procesos con Linux x86-64, Xvfb a 1440 × 900, Mesa lavapipe y Rust 1.100.1. El ejecutable pesaba 45 054 360 bytes. Se obtuvo un RSS mediano de 177,82 MiB en Inicio y 180,18 MiB al abrir 1 000 escenas. Tras dos recorridos de 200 cambios el segundo valor quedó en 180,30 MiB. Se observó un 0,467 % de un núcleo en reposo en ese proyecto y 14,154 % al introducir cinco letras por segundo en un texto de 50 000 palabras. El pico mediano en las pruebas de pegado de dos millones de palabras fue de 210,87 MiB. La máquina se compartía con trabajo de desarrollo. Esta compilación es anterior a los cambios de autoguardado y selección.

### Guardado sin interrumpir la escritura

El caso `autosave` introduce 60 letras a cinco pulsaciones por segundo sobre una escena de 50 000 palabras. Antes de la pausa de medio segundo se lee el archivo en modo de solo lectura y se exige que el cuerpo contenga una revisión intermedia completa. A continuación se espera la persistencia exacta de las 60 letras. No hay guardado manual. Si alguna espera entre teclas alcanza 500 ms, el ensayo falla. La columna de tiempo final incluye la verificación de SQLite.

## Integridad del pegado en 1.2.0

En los ensayos preliminares se interrumpieron tres pegados de dos millones de palabras en un solo párrafo. Dos fueron con 1.1.1 y uno con una [compilación preliminar del rediseño](https://github.com/tuysh/Lunita-Studio/commit/5609c0ecb4267fdbd43efecfe46aed46a34e631c) con el subrayado desactivado. El cronómetro agotó los 30 segundos sin detectar texto en pantalla. Ese dato por sí solo no identifica la causa.

Para reproducir la interrupción se programó una pausa de 80 ms en el emisor externo `xclip` entre 3 y 50 ms después de **Ctrl+V**. Con la compilación de prueba se hicieron diez intentos con pausa y dos sin ella. Fallaron siete de los diez con pausa. Lunita conservó el texto original y mostró un aviso. El emisor podía seguir esperando que se completara la primera petición mientras el editor intentaba otra.

Con la [corrección de X11](https://github.com/tuysh/Lunita-Studio/commit/a9b203d1932638828dba22d7b48eb2fea73dac75), el editor mantiene la petición inicial hasta recibir el bloque final o agotar el tiempo de espera. Se guardaron y deshicieron los 24 pegados de control, 21 con pausa y tres sin ella. Después se repitieron los ensayos de rendimiento desde cero.

En X11 se enviaron seis pulsaciones justo después de **Ctrl+V** y otras 36 después de cerrar y reabrir la historia. La [prueba de escritura tras pegar](../scripts/smoke_paste.py) comprobó las 42 letras, su posición en el texto y la integridad de SQLite en los tres casos. Se usaron 500 000 y 2 000 000 de palabras en párrafos de doce y 2 000 000 en un único párrafo.

El [ensayo de transferencia incremental](../scripts/slow_clipboard.py) que se ejecuta en GitHub Actions solo permite una petición de datos y añade una demora de 48 ms antes del segundo bloque. Una letra escrita durante la espera quedó después del texto pegado. Al cortar el envío tras el primer bloque, el editor conservó la selección. Se verificaron el texto guardado y la recuperación del original con **Ctrl+Z** en ambos casos.

```sh
app=dist/v1.2.0/Lunita-Studio-1.2.0-x86_64.AppImage
export APPIMAGE_EXTRACT_AND_RUN=1 LUNITA_PRIVATE_XVFB=1
xvfb-run -a -s '-screen 0 1440x900x24' python3 scripts/smoke_paste.py "$app"
xvfb-run -a -s '-screen 0 1440x900x24' python3 scripts/measure_linux.py "$app" \
  --runs 2 --idle 0 --cases x11-transfer
```

### Pegado en Wayland

La prueba de Wayland utiliza un compositor Cage con salida virtual, `wtype` y `wl-clipboard`. Cada ejecución crea un directorio de usuario, una configuración y un socket de Wayland temporales. Se retira `DISPLAY` del proceso de Lunita para exigir el protocolo Wayland nativo. Hace falta un controlador Vulkan funcional.

```sh
python3 scripts/smoke_wayland.py dist/v1.2.0/Lunita-Studio-1.2.0-x86_64.AppImage
```

Se probó en Debian 13 con wlroots 0.18 y Mesa lavapipe. El AppImage abrió la historia de ejemplo y recibió desde el portapapeles externo un fragmento con 50 000 palabras, tildes, eñes, emojis compuestos y saltos de línea. Se compararon los 500 000 bytes UTF-8 del fragmento y el texto previo tras el autoguardado. Después de deshacer se cerró el editor antes de la siguiente pausa de autoguardado. El archivo resultante coincidió con el original en todo el cuerpo de la escena. El objetivo aquí es la integridad de los datos. Las cifras de latencia y memoria de las tablas proceden de X11.
