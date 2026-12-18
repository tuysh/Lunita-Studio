# Publicar Lunita Studio para Linux

El [flujo de publicación](../.github/workflows/release.yml) usa un único ejecutable de Rust para generar AppImage, RPM y DEB para GNU/Linux x86-64. Los tres incluyen las tipografías, la ilustración, el icono, la guía y los avisos de terceros. La publicación adjunta los tres paquetes y `SHA256SUMS`.

## Ensayar una versión

En [GitHub Actions](https://github.com/tuysh/Lunita-Studio/actions/workflows/release.yml), elige **Run workflow** sobre la rama que quieras probar. Los cambios en el empaquetado que llegan a `main` también ejecutan un ensayo. Al finalizar, el archivo descargable `lunita-linux-x86_64` de esa ejecución contiene los paquetes de prueba, las sumas y las notas. Se conserva siete días.

En un ensayo se compila y se comprueban los paquetes. La publicación se activa exclusivamente al enviar una etiqueta de versión. El [flujo de pruebas de Rust](../.github/workflows/checks.yml) también se puede ejecutar por separado.

## Cuándo se reutiliza la compilación

Cada flujo tiene su propia caché de dependencias de Cargo. Clippy y las pruebas usan el perfil de desarrollo. Los instaladores usan el de producción. Solo las ejecuciones sobre `main` guardan cachés. Las propuestas de cambio y las etiquetas pueden leer las de la rama predeterminada. Los módulos de Lunita se vuelven a compilar y los tres paquetes se generan y verifican en cada ensayo.

La primera ejecución descarga y compila las dependencias. La clave de [rust-cache](https://github.com/Swatinem/rust-cache/tree/d1527c8f67ef9af357290475d4af4b0fab8f12e0) incluye el compilador y los archivos de Cargo. Si cambian las dependencias, la acción intenta recuperar una caché compatible y Cargo decide qué debe reconstruir. En el registro de **Reutilizar dependencias de Rust** se puede comprobar qué clave se recuperó. GitHub puede retirar cachés por espacio o inactividad.

Al subir varios cambios seguidos a `main` o actualizar una misma propuesta de cambio, GitHub cancela las comprobaciones en curso que el nuevo envío sustituye. Las etiquetas y las ejecuciones manuales se mantienen separadas.

Para reproducir el paralelismo de GitHub, añade `--jobs 3` al empaquetador y `--smoke-jobs 4` al verificador junto a `--smoke`. Sin esas opciones los dos scripts trabajan en serie. Cada prueba gráfica tiene su propia pantalla virtual, directorio temporal y portapapeles.

## Publicar una versión estable

1. Actualiza el campo `version` de `[workspace.package]` en [Cargo.toml](../Cargo.toml). Regenera [Cargo.lock](../Cargo.lock) con `cargo metadata --format-version 1 --filter-platform x86_64-unknown-linux-gnu > /dev/null`. Revisa que los seis paquetes de Lunita compartan la nueva versión.
2. Revisa las [notas](../packaging/linux/RELEASE.md) y los ejemplos de instalación. Guarda los cambios en Git y sube la rama de la versión que vas a publicar.
3. En el commit que quieres distribuir crea y envía una etiqueta anotada. La versión 1.2.1 usa estos comandos.

```sh
git tag -a v1.2.1 -m "Lunita Studio 1.2.1"
git push origin refs/tags/v1.2.1
```

El formato admitido es `vMAYOR.MENOR.PARCHE`. La etiqueta tiene que coincidir con la versión exacta en Cargo. Para una corrección ya publicada se crea una versión nueva.

## Qué se comprueba

- El equipo de compilación usa Ubuntu 22.04, Rust 1.100.1 y las versiones de dependencias de `Cargo.lock`. Las acciones externas se fijan por commit.
- El [empaquetador](../scripts/package_linux.py) comprueba la versión del ejecutable. Descarga versiones concretas de appimagetool y del entorno de ejecución de AppImage y valida sus huellas antes de usarlos. RPM y DEB incluyen los metadatos de escritorio, el icono y la asociación de archivos `.lun`.
- El AppImage da prioridad al conjunto XKB del escritorio si están disponibles las tres bibliotecas de teclado. Así puede leer la tabla de composición de la distribución. El verificador comprueba también la presencia y la carga de las bibliotecas incluidas para equipos que las necesiten.
- El [verificador](../scripts/verify_linux.py) abre los tres contenedores en directorios temporales, valida las sumas, compara los ejecutables con la compilación original y comprueba sus versiones, el tipo MIME y la entrada de escritorio. Dos trabajos independientes reciben los mismos paquetes en Ubuntu 22.04 y 24.04 y vuelven a comprobar que el ejecutable coincide con la huella del original. En pantallas Xvfb privadas, cada trabajo abre Inicio con el DEB, pega y deshace 50 000 palabras con el RPM y prueba la escritura con el AppImage. El DEB también añade un comentario, inserta texto antes del pasaje y abre la compilación mediante la paleta. El verificador contrasta el DOCX con el proyecto y con la copia automática generada al salir. La nota y su posición actualizada deben conservarse en el proyecto y la copia. La nota debe quedar fuera del DOCX. En el AppImage también verifica la autocorrección opcional, la conservación del pegado, las sugerencias, la eliminación de una repetición y la recuperación del texto con Ctrl+Z. Los tres paquetes deben contener los avisos de licencia de Spellbook y RLA-ES.
- La [prueba del portapapeles](../scripts/slow_clipboard.py) verifica el pegado con formato y sin él dentro de la aplicación y la recepción de texto en UTF-8 y Latin-1 desde X11. Después envía texto Unicode al RPM en bloques de 64 KiB, con una pausa de 48 ms antes del segundo. El emisor solo admite una petición de datos. Se teclea una letra durante la pausa y se verifica su posición al guardar. Dos pasos de deshacer recuperan la historia. Si el emisor interrumpe la transferencia, la siguiente tecla debe sustituir la selección original. Solo esta prueba necesita `python3-xlib`.
- Al recibir el tag se repiten las pruebas de Rust. Solo el trabajo de publicación tiene permiso para escribir en el repositorio. Descarga el resultado verificado, vuelve a calcular las tres huellas y comprueba que la etiqueta aún apunta al commit compilado. Usa el token temporal de GitHub Actions.
- Las sumas SHA-256 sirven para verificar la integridad de cada descarga. Estos paquetes se distribuyen sin firma GPG. El ensayo gráfico no instala programas en el sistema anfitrión.

## Reproducir el empaquetado

El [script de dependencias](../scripts/linux_dependencies.sh) enumera los paquetes que se instalan en Ubuntu. Si los tienes y dispones de Rust, ejecuta desde la raíz del proyecto lo siguiente.

```sh
python3 scripts/package_linux.py --release --tag v1.2.1 --output dist/v1.2.1
python3 scripts/verify_linux.py --tag v1.2.1 --output dist/v1.2.1 --smoke
```

Puedes proporcionar rutas locales mediante `APPIMAGETOOL` y `APPIMAGE_RUNTIME` para reutilizar las herramientas verificadas. La versión de glibc que necesita cada compilación depende de la distribución en la que se enlazó. En una compilación local consulta `dpkg-deb -f dist/v1.2.1/*.deb Depends` o `rpm -qp --requires dist/v1.2.1/*.rpm`.

## Comprobar una actualización de Lunita

La [prueba de actualización](../scripts/smoke_upgrade.py) usa ventanas reales en una pantalla virtual privada y un directorio temporal por versión. Cada versión antigua crea y edita su propio ejemplo con tildes y un emoji. La compilación nueva abre ese archivo, comenta un pasaje y escribe delante. La prueba compara los textos, el formato, el orden y las notas, y verifica la copia automática. Al final, la versión antigua edita **solo una copia**. La nota debe conservar el texto y la cita, con el vínculo desactivado.

Para repetirla, descarga los AppImage de las versiones anteriores y sus sumas desde [GitHub Releases](https://github.com/tuysh/Lunita-Studio/releases). En este ejemplo cada carpeta contiene únicamente el AppImage de esa versión y su archivo `SHA256SUMS`. El primer argumento de la prueba es el ejecutable nuevo.

```sh
set -e
for tag in v1.0.0 v1.1.0 v1.1.1; do
  dir="dist/github-$tag"
  gh release download "$tag" --pattern '*.AppImage' --pattern SHA256SUMS --dir "$dir"
  (cd "$dir" && sha256sum --check --ignore-missing SHA256SUMS && chmod +x ./*.AppImage)
done
LUNITA_PRIVATE_XVFB=1 xvfb-run -a -s '-screen 0 1440x900x24' \
  python3 scripts/smoke_upgrade.py dist/v1.2.1/*.AppImage \
  dist/github-v1.0.0/*.AppImage dist/github-v1.1.0/*.AppImage dist/github-v1.1.1/*.AppImage
```

La prueba utiliza las dependencias del grupo `smoke` y el modo de extracción de AppImage. No instala las versiones antiguas en el equipo.
