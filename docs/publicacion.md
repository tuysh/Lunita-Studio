# Publicar Lunita Studio para Linux

El [flujo de publicación](../.github/workflows/release.yml) usa un único ejecutable de Rust para generar AppImage, RPM y DEB para GNU/Linux x86-64. Los tres incluyen las tipografías, la ilustración, el icono, la guía y los avisos de terceros. La publicación adjunta los tres paquetes y `SHA256SUMS`.

## Ensayar una versión

En [GitHub Actions](https://github.com/tuysh/Lunita-Studio/actions/workflows/release.yml), elige **Run workflow** sobre la rama que quieras probar. Los cambios en el empaquetado que llegan a `main` también ejecutan un ensayo. Al finalizar, el archivo descargable `lunita-linux-x86_64` de esa ejecución contiene los paquetes de prueba, las sumas y las notas. Se conserva siete días.

En un ensayo se compila y se comprueban los paquetes. La publicación se activa exclusivamente al enviar una etiqueta de versión. El [flujo de pruebas de Rust](../.github/workflows/checks.yml) también se puede ejecutar por separado.

## Publicar una versión estable

1. Actualiza el campo `version` de `[workspace.package]` en [Cargo.toml](../Cargo.toml). Regenera [Cargo.lock](../Cargo.lock) con `cargo metadata --format-version 1 --filter-platform x86_64-unknown-linux-gnu > /dev/null`. Revisa que los seis paquetes de Lunita compartan la nueva versión.
2. Revisa las [notas](../packaging/linux/RELEASE.md) y los ejemplos de instalación, guarda los cambios en Git y sube el commit a `main`.
3. En el commit que quieres distribuir crea y envía una etiqueta anotada. La versión 1.2.0 usa estos comandos.

```sh
git tag -a v1.2.0 -m "Lunita Studio 1.2.0"
git push origin refs/tags/v1.2.0
```

El formato admitido es `vMAYOR.MENOR.PARCHE`. La etiqueta tiene que coincidir con la versión exacta en Cargo. Para una corrección ya publicada se crea una versión nueva.

## Qué se comprueba

- El equipo de compilación usa Ubuntu 22.04, Rust 1.100.1 y las versiones de dependencias de `Cargo.lock`. Las acciones externas se fijan por commit.
- El [empaquetador](../scripts/package_linux.py) comprueba la versión del ejecutable. Descarga versiones concretas de appimagetool y del entorno de ejecución de AppImage y valida sus huellas antes de usarlos. RPM y DEB incluyen los metadatos de escritorio, el icono y la asociación de archivos `.lun`.
- El AppImage da prioridad al conjunto XKB del escritorio si están disponibles las tres bibliotecas de teclado. Así puede leer la tabla de composición de la distribución. El verificador comprueba también la presencia y la carga de las bibliotecas incluidas para equipos que las necesiten.
- El [verificador](../scripts/verify_linux.py) abre los tres contenedores en directorios temporales, valida las sumas, compara los ejecutables con la compilación original y comprueba sus versiones, el tipo MIME y la entrada de escritorio. Dos trabajos independientes reciben los mismos paquetes en Ubuntu 22.04 y 24.04 y vuelven a comprobar que el ejecutable coincide con la huella del original. En pantallas Xvfb privadas, cada trabajo abre Inicio con el DEB, pega y deshace 50 000 palabras con el RPM y prueba la escritura con el AppImage. El DEB también añade un comentario, inserta texto antes del pasaje y abre la compilación mediante la paleta. El verificador contrasta el DOCX con el proyecto y con la copia automática generada al salir. La nota y su posición actualizada deben conservarse en el proyecto y la copia. La nota debe quedar fuera del DOCX. En el AppImage también verifica la autocorrección opcional, la conservación del pegado, las sugerencias, la eliminación de una repetición y la recuperación del texto con Ctrl+Z. Los tres paquetes deben contener los avisos de licencia de Spellbook y RLA-ES.
- Al recibir el tag se repiten las pruebas de Rust. Solo el trabajo de publicación tiene permiso para escribir en el repositorio. Descarga el resultado verificado, vuelve a calcular las tres huellas y comprueba que la etiqueta aún apunta al commit compilado. Usa el token temporal de GitHub Actions.
- Las sumas SHA-256 sirven para verificar la integridad de cada descarga. Estos paquetes se distribuyen sin firma GPG. El ensayo gráfico no instala programas en el sistema anfitrión.

## Reproducir el empaquetado

El [script de dependencias](../scripts/linux_dependencies.sh) enumera los paquetes que se instalan en Ubuntu. Si los tienes y dispones de Rust, ejecuta desde la raíz del proyecto lo siguiente.

```sh
python3 scripts/package_linux.py --release --tag v1.2.0 --output dist/v1.2.0
python3 scripts/verify_linux.py --tag v1.2.0 --output dist/v1.2.0 --smoke
```

Puedes proporcionar rutas locales mediante `APPIMAGETOOL` y `APPIMAGE_RUNTIME` para reutilizar las herramientas verificadas. La versión de glibc que necesita cada compilación depende de la distribución en la que se enlazó. En una compilación local consulta `dpkg-deb -f dist/v1.2.0/*.deb Depends` o `rpm -qp --requires dist/v1.2.0/*.rpm`.
