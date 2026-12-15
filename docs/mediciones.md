# Medir el editor en Linux

La prueba de integración ejecuta un proceso nuevo de Lunita por caso y repetición, con su propio proyecto y configuración temporales. Requiere Xvfb, xauth, xdotool, xclip, libX11, libXtst, Python 3.10 o superior y Vulkan. En Linux sin GPU, Mesa proporciona lavapipe.

Usa siempre una pantalla virtual privada. La prueba introduce pulsaciones y modifica su portapapeles.

```sh
cargo build --release --locked
LUNITA_PRIVATE_XVFB=1 xvfb-run -a -s '-screen 0 1440x900x24' \
  python3 scripts/measure_linux.py target/release/lunita-studio \
  --runs 3 --idle 30 > mediciones.jsonl
```

Puedes limitar los casos con `--cases paste-12-50000 paste-100-50000 paste-50000-50000`. Cada sufijo indica palabras por párrafo y palabras totales. El caso `paste-12-500000` comprueba un pegado diez veces mayor. Se usa el mismo patrón de 50 000 palabras y 264 530 caracteres que en las mediciones anteriores de OpenWriting.

- **Pegado**. XTest envía Ctrl+V y se muestrea una zona vacía del editor hasta que aparecen píxeles de texto. Luego se guarda, se lee el cuerpo en SQLite y se compara con el texto completo más el contenido previo. Se deshace, se guarda de nuevo y se verifica el original.
- **Escritura**. Se insertan 36 letras en una escena de 50 000 palabras y se comprueba su persistencia. Se informa el tiempo desde la tecla hasta el primer cambio en el renglón.
- **Navegación**. Se recorre el manuscrito dos veces, hasta 100 escenas hacia delante y otras tantas hacia atrás en cada vuelta. La sonda observa el número de escena impreso en la primera línea del texto. El caso `scenes-1000-blob` añade 64 MiB de datos inertes en una tabla ajena al formato para detectar lecturas del archivo completo. Es una prueba de E/S, sin decodificación de adjuntos.
- **Inicio**. Se mide desde la creación del proceso hasta el primer texto del cuerpo, incluido el ajuste de la ventana a 1440 × 900. La primera ejecución puede aprovechar la caché del sistema. La prueba no vacía la caché del kernel.
- **Memoria y CPU**. Las cifras en MiB proceden de `/proc/PID/status` y `smaps_rollup`. RSS incluye páginas compartidas, PSS prorratea su coste y el pico es VmHWM. El coste de CPU se calcula respecto a un único núcleo a partir de utime y stime durante el intervalo indicado. Se mide el proceso de la aplicación. Ni el servidor X ni la memoria de una GPU externa forman parte de esos contadores.

Xvfb ayuda a detectar regresiones en el mismo entorno. La lectura de píxeles tiene su propio coste. Estos datos no predicen la latencia de un monitor o de una GPU física. Las zonas de observación dependen de la disposición inicial del editor. Si cambia la interfaz, comprueba las coordenadas antes de comparar.

## Núcleo de texto

```sh
cargo run --release --locked -p lunita-domain --example latency
```

Este ensayo separa la inserción y la escritura en memoria del trabajo del sistema gráfico, el portapapeles y el almacenamiento. Muestra los percentiles 50 y 95 de las muestras individuales.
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
