Lunita Studio 1.1.0 da más espacio a las escenas y permite revisar el peso de cada parte del libro. Puedes abrir directamente las historias `.lun` de la versión 1.0.0.

### Novedades

- **Inicio** muestra la fecha de modificación de hasta ocho historias. Pasa el puntero por una fila o usa Tab para ver la × que la retira de Recientes. El ejemplo queda disponible en **Abrir ejemplo**.
- Los **controles de ventana** permiten minimizar, maximizar y cerrar la aplicación. Lunita espera a que se guarden los cambios al cerrar. Si el archivo está en uso, puedes reintentar o guardar una copia. Si también falla la copia, ambos avisos permanecen visibles.
- **Proyecto** cede espacio a las escenas. El faro se repliega al crecer el árbol y la meta del manuscrito se compacta en ventanas bajas.
- **Fichas y Esquema** conservan las partes del libro. Puedes plegar una parte y seguir viendo su total de palabras. Cuando la meta es parcial, el Inspector muestra cuántas escenas cubre y calcula el progreso solo con esas palabras.
- **Vista** reúne escritura continua, editor dividido y concentración. El pie identifica el panel activo. En concentración, los controles se desvanecen al escribir y vuelven al mover el puntero. Sal con **F11** o **Esc**.
- [**Buscar y reemplazar**](https://github.com/tuysh/Lunita-Studio/blob/v1.1.0/docs/img/reemplazar.png) conserva ambos campos al avanzar con **Intro**. **Ctrl+H** permite cambiar una aparición o todas las pendientes en la escena activa. Puedes distinguir mayúsculas, buscar palabras completas y activar expresiones regulares. **Deshacer** revierte el último cambio o el lote entero.
- **Inspector** distingue las áreas editables de Sinopsis y Notas. El reloj indica cuántas instantáneas tiene la escena. Pulsa **F9** para verlas en hora local.
- Al [**comparar versiones**](https://github.com/tuysh/Lunita-Studio/blob/v1.1.0/docs/img/comparar.png), el texto actual destaca lo añadido y la instantánea muestra lo retirado. Usa las flechas para saltar entre cambios en ambos textos. La cabecera indica la diferencia de palabras y las ventanas estrechas ofrecen pestañas. Al restaurar, Lunita guarda el texto anterior como una instantánea más.
- El **tema oscuro** gana contraste y resalta el panel activo. Las etiquetas usan tonos neutros y los recuentos comparten el mismo separador de miles. Cambia el tema en **Preferencias** o con **Ctrl+Mayús+L**.

[Ver capturas y guía de uso](https://github.com/tuysh/Lunita-Studio/blob/v1.1.0/docs/guia.md) · [Mediciones de Linux](https://github.com/tuysh/Lunita-Studio/blob/v1.1.0/docs/mediciones.md)

### Descargas para Linux x86-64

Elige un paquete. Los tres contienen el mismo ejecutable.

| Formato | Instalación o uso |
| --- | --- |
| AppImage | Dale permiso de ejecución y ábrelo. Si FUSE no está disponible, ejecútalo con `--appimage-extract-and-run`. |
| DEB | En Ubuntu o Debian, abre el archivo en el instalador de software o ejecuta `sudo apt install ./lunita-studio_1.1.0_amd64.deb`. |
| RPM | En Fedora y distribuciones compatibles, ejecuta `sudo dnf install ./lunita-studio-1.1.0-1.x86_64.rpm`. |

Se necesita una sesión X11 o Wayland, glibc 2.35 o posterior y un controlador Vulkan u OpenGL compatible. Si la ventana aparece en negro, elige **Abrir con OpenGL** en el menú contextual del lanzador o añade `--opengl` al comando de inicio.

Para comprobar tu descarga, guarda también `SHA256SUMS` en la misma carpeta y ejecuta `sha256sum --ignore-missing --check SHA256SUMS`.

### Antes de importar

Conserva una copia independiente. La importación de Scrivener es parcial y experimental. Usa el archivo `.scrivx` dentro de su carpeta y revisa el resultado. Los adjuntos permanecen en el original. También puedes importar TXT, RTF y proyectos de OpenWriting. Consulta los [formatos y límites](https://github.com/tuysh/Lunita-Studio/blob/v1.1.0/docs/formato-lun.md).

La compilación reúne el manuscrito en texto, Markdown o HTML. El diseño de portadas y páginas y la personalización de PDF quedan pendientes.
