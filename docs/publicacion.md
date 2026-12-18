# Publicar Lunita Studio para Linux

El [flujo de publicación](../.github/workflows/release.yml) compila Lunita una vez y distribuye el mismo ejecutable en **Flatpak** y **AppImage** para Linux x86-64. Ambos contienen las tipografías, la ilustración, el icono, la guía y los avisos de terceros. Cada publicación adjunta los dos paquetes y `SHA256SUMS`.

## Ensayar una versión

En [GitHub Actions](https://github.com/tuysh/Lunita-Studio/actions/workflows/release.yml), elige **Run workflow** sobre la rama que quieras probar. Los cambios de empaquetado que llegan a `main` también ejecutan un ensayo. Abre una ejecución que haya terminado correctamente y descarga `lunita-linux-x86_64`. El ZIP contiene los dos paquetes de prueba, las sumas y las notas. Se conserva siete días en ejecuciones manuales y etiquetas, y dos días en los ensayos automáticos de `main`. Consulta la [guía de instalación](../packaging/linux/LEEME.md) para probarlos.

Solo el envío de una etiqueta de versión activa la publicación. El [flujo de pruebas de Rust](../.github/workflows/checks.yml) también se puede ejecutar por separado.

## Cuándo se reutiliza la compilación

El [flujo del contenedor de compilación](../.github/workflows/container.yml) publica en GitHub Container Registry una imagen Ubuntu 22.04 con las bibliotecas de desarrollo y empaquetado, Rust 1.100.1 (`rust-lld` incluido) y las herramientas verificadas de AppImage. Si la etiqueta correspondiente a la huella actual de [Dockerfile](../packaging/ci/Dockerfile) y [linux_dependencies.sh](../scripts/linux_dependencies.sh) aún no está publicada (por ejemplo en una bifurcación o al modificar dependencias en una propuesta de cambio), [ci_container.sh](../scripts/ci_container.sh) prepara automáticamente el entorno equivalente en la máquina virtual del trabajo.

Cada flujo tiene su propia caché de dependencias de Cargo. Clippy y las pruebas comparten las mismas características (`--features driver`) sobre el perfil de desarrollo. Los instaladores usan el de producción. Solo las ejecuciones sobre `main` guardan cachés. Las propuestas de cambio y las etiquetas pueden leer las de la rama predeterminada. Los módulos de Lunita se vuelven a compilar y los dos paquetes se generan y verifican en cada ensayo.

La primera ejecución descarga y compila las dependencias. La clave de [rust-cache](https://github.com/Swatinem/rust-cache/tree/d1527c8f67ef9af357290475d4af4b0fab8f12e0) incluye la versión fijada del compilador, las opciones de enlazado y los archivos de Cargo. Si cambian las dependencias, la acción intenta recuperar una caché compatible y Cargo decide qué debe reconstruir. En el registro de **Reutilizar dependencias de Rust** puedes comprobar qué clave se recuperó. GitHub puede retirar cachés por espacio o inactividad.

Cuando no se usa el contenedor precompilado, las dos herramientas de AppImage tienen una caché independiente que se renueva al modificar el empaquetador. Antes de ejecutarlas se verifica su SHA-256, también cuando se recuperan de la caché o de la imagen. Si falta una herramienta o la copia guardada no coincide, Lunita descarga la versión fijada y verifica sus bytes. Una descarga con una huella incorrecta detiene la compilación. El entorno base de Flathub también se guarda en caché sobre `main` antes de instalar el paquete del ensayo.

Al subir varios cambios seguidos a `main` o actualizar una misma propuesta de cambio, GitHub cancela las comprobaciones en curso que el nuevo envío sustituye. Las etiquetas y las ejecuciones manuales se mantienen separadas.

## Qué se comprueba

1. **Compilación**. El equipo usa Ubuntu 22.04, Rust 1.100.1 y las dependencias de `Cargo.lock`. Las acciones externas se fijan por commit. El [empaquetador](../scripts/package_linux.py) comprueba la versión del ejecutable y valida las huellas de las herramientas de AppImage antes de usarlas.
2. **Paquetes**. El [verificador](../scripts/verify_linux.py) comprueba las sumas, extrae los paquetes en directorios temporales y compara ambos ejecutables con el original. Revisa la versión, el identificador de escritorio `me.lunita.Studio`, la asociación de `.lun`, el icono y las licencias de Spellbook y RLA-ES. En AppImage prueba las bibliotecas de teclado incluidas. En Flatpak compara los permisos y el entorno de ejecución con [flatpak.ini](../packaging/linux/flatpak.ini) y valida los metadatos de instalación.
3. **Escritura**. Los ensayos automáticos de `main` ejecutan las pruebas gráficas en Ubuntu 22.04; las etiquetas y las ejecuciones manuales las repiten en Ubuntu 22.04 y 24.04. Cada trabajo recibe los mismos paquetes y verifica de nuevo las huellas antes de abrir seis pantallas Xvfb en paralelo. Con el ejecutable extraído del Flatpak prueban Inicio, el pegado de 50 000 palabras, deshacer y el [portapapeles de X11](../scripts/slow_clipboard.py), incluidas las transferencias lentas e interrumpidas. También comprueban que un comentario conserva su posición en la historia y su copia de seguridad y que queda fuera del DOCX. Con AppImage prueban escritura, autocorrección, sugerencias y recuperación del texto con Ctrl+Z.
4. **Instalación real**. En Ubuntu 22.04 se recupera o descarga Freedesktop Platform y el controlador gráfico de Flathub. Tras instalar el paquete, la [prueba de intercambio](../scripts/smoke_flatpak.py) edita una historia en AppImage y después en Flatpak. Comprueba que la ventana usa el identificador correcto y que Flatpak solo ve los archivos de prueba permitidos. Verifica las preferencias, los recientes, la integridad de SQLite y la copia automática. Termina abriendo y editando una copia recuperada en AppImage.
5. **Publicación**. Al recibir una etiqueta también se ejecutan las pruebas de Rust. Solo el trabajo final tiene permiso de escritura. Vuelve a calcular las dos sumas y comprueba que la etiqueta aún apunta al commit compilado antes de crear la versión en GitHub Releases.

El archivo `.flatpak` se distribuye directamente desde GitHub. Flathub proporciona el entorno de ejecución. Para actualizar la aplicación hay que instalar el siguiente paquete. Las sumas SHA-256 permiten verificar la integridad de cada descarga. Los paquetes se distribuyen sin firma GPG.

## Reproducir el empaquetado

El [script de dependencias](../scripts/linux_dependencies.sh) contiene los grupos `release` y `smoke` para Ubuntu. El empaquetado usa `curl`, `flatpak`, `ostree`, `appstream`, `librsvg2-bin`, `librsvg2-common`, `desktop-file-utils` y `shared-mime-info`. Con las dependencias y Rust instalados, ejecuta desde la raíz del proyecto lo siguiente.

```sh
python3 scripts/package_linux.py --release --tag v1.3.0 --jobs 2 --output dist/v1.3.0
python3 scripts/verify_linux.py --tag v1.3.0 --output dist/v1.3.0 --smoke --smoke-jobs 6
```

Sin `--jobs` y `--smoke-jobs` los scripts trabajan en serie. Las pruebas usan pantallas Xvfb privadas, directorios temporales y portapapeles independientes. Estos dos comandos permiten comprobar los archivos sin instalar el paquete ni el SDK de Flatpak.

Puedes proporcionar rutas locales mediante `APPIMAGETOOL` y `APPIMAGE_RUNTIME` para reutilizar las herramientas verificadas. La versión de glibc necesaria depende de la distribución en la que se enlazó el ejecutable. Para la distribución oficial se usa el binario de Ubuntu 22.04. Los parámetros opcionales `--deb` y `--rpm` siguen disponibles para compilaciones locales fuera de `--release`.

Para repetir también la prueba de intercambio en una cuenta de pruebas, [instala el Flatpak](../packaging/linux/LEEME.md#flatpak) de este ensayo con `--user` y ejecuta lo siguiente.

```sh
LUNITA_PRIVATE_XVFB=1 xvfb-run -a -s '-screen 0 1440x900x24' \
  dbus-run-session -- python3 scripts/smoke_flatpak.py --tag v1.3.0 dist/v1.3.0/*.AppImage
```

Para probar el pegado de Unicode en Wayland, instala también Cage, `wtype` y `wl-clipboard`. La [prueba local](../scripts/smoke_wayland.py) abre un compositor privado y compara el texto guardado antes y después de deshacer.

```sh
python3 scripts/smoke_wayland.py dist/v1.3.0/*.AppImage
python3 scripts/smoke_wayland.py --flatpak
```

## Comprobar una actualización de Lunita

La [prueba de actualización](../scripts/smoke_upgrade.py) usa ventanas reales en una pantalla virtual privada y un directorio temporal por versión. Cada versión anterior crea y edita su propio ejemplo con tildes y un emoji. La compilación nueva abre ese archivo, comenta un pasaje y escribe delante. La prueba compara los textos, el formato, el orden y las notas, y verifica la nueva copia automática. Al final, la versión anterior edita **solo una copia**. Desde 1.2.0 la nota debe seguir al pasaje. Las ediciones anteriores conservan la nota y la cita con el vínculo desactivado.

Para repetirla, descarga los AppImage anteriores y sus sumas desde [GitHub Releases](https://github.com/tuysh/Lunita-Studio/releases). En este ejemplo cada carpeta contiene únicamente el AppImage de esa versión y su archivo `SHA256SUMS`. El primer argumento de la prueba es el ejecutable nuevo.

```sh
set -e
for tag in v1.0.0 v1.1.0 v1.1.1 v1.2.0; do
  dir="dist/github-$tag"
  gh release download "$tag" --pattern '*.AppImage' --pattern SHA256SUMS --dir "$dir"
  (cd "$dir" && sha256sum --check --ignore-missing SHA256SUMS && chmod +x ./*.AppImage)
done
LUNITA_PRIVATE_XVFB=1 xvfb-run -a -s '-screen 0 1440x900x24' \
  python3 scripts/smoke_upgrade.py dist/v1.3.0/*.AppImage \
  dist/github-v1.0.0/*.AppImage dist/github-v1.1.0/*.AppImage \
  dist/github-v1.1.1/*.AppImage dist/github-v1.2.0/*.AppImage
```

## Publicar una versión estable

1. Actualiza `version` de `[workspace.package]` en [Cargo.toml](../Cargo.toml). Regenera [Cargo.lock](../Cargo.lock) con `cargo metadata --format-version 1 --filter-platform x86_64-unknown-linux-gnu > /dev/null`. Revisa que los seis paquetes de Lunita compartan la nueva versión.
2. Revisa las [notas](../packaging/linux/RELEASE.md), los ejemplos de instalación y los enlaces a la versión estable. Sube el commit a `main` y comprueba el resultado del ensayo.
3. En el commit que quieres distribuir crea y envía una etiqueta anotada. Para la versión 1.3.0 los comandos son los siguientes.

```sh
git tag -a v1.3.0 -m "Lunita Studio 1.3.0"
git push origin refs/tags/v1.3.0
```

El formato admitido es `vMAYOR.MENOR.PARCHE`. La etiqueta tiene que coincidir con la versión exacta en Cargo. Para corregir una versión ya publicada se crea una versión nueva.
