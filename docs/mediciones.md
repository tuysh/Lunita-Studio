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
