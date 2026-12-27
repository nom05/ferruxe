# Decisiones

## Gramática

- **`f F ; ,` dan la vuelta a la lista** cuando van solos, y no cuando amplían una
  selección o siguen a un operador. Es lo que documenta vifm.
- **`F` tampoco es movimiento tras un operador**, igual que `f`. `;` y `,` sí.
- **`,` tras un operador** también espera `timeoutlen` si puede ser prefijo.
- **Secuencia rota** (`,j`): se ejecuta el prefijo completo y se vuelve a leer el
  resto, como en Vim.
- **Atajos del usuario que empiezan por 1-9:** son un error de configuración; el
  contador siempre ganaría.
- **`V` y `v`** hacen lo mismo, porque todo es por líneas.
- **`H` y `L` dan la vuelta**; `Q` en la última pestaña sale guardando, como `:q`.
- **Teclas escritas tras `l`** esperan al directorio nuevo hasta 250 ms. Así `lj`
  baja en el directorio abierto; con un disco lento, la interfaz sigue respondiendo.

## Lista

- **Orden por nombre** sensible a mayúsculas, como vifm en Linux. El menú `S`
  ofrece también «nombre (Aa)».
- **`=`** es una expresión regular con `smartcase` que se borra al cambiar de
  directorio, como en vifm. Mientras no es válida, se busca literal.
- **Filtrar** se hace en el hilo principal: es cálculo puro, sin disco, y así
  las teclas siguientes ven ya la lista filtrada.
- **`Ctrl-w o`** deja un solo panel, y `w` pone la preview al lado.
- **`Ctrl-u` y `Ctrl-w x`** cambian el contenido; el lado activo sigue siendo el mismo.

## Sesión y programas

- **Sin argumentos** se recupera la sesión anterior, como con `savedirs` de vifm.
  `fe .` abre el directorio actual.
- **Marcas:** las de la sesión tapan a las de la configuración. Al guardar se
  conservan las que haya guardado otra instancia con otras letras.
- **`editor`** no tiene valor por defecto: se usa `$VISUAL`, `$EDITOR` o `vi`. Desde la fase
  8c, antes va `nvim`.
- **En la fase 1 todo fichero normal se abre con el editor**; las reglas llegan
  en la 3. Tuberías, sockets y dispositivos no se abren, porque bloquearían.
- **Pegar texto** fuera de un campo de texto se ignora: si no, pegar «dd» sería
  una orden.
- **Teclado de kitty:** se activa sin preguntar a la terminal. Las que no lo
  conocen lo ignoran, y preguntar retrasaría el arranque.

## Fase 1: qué se ha incluido

- El modo Visual y `t` solo seleccionan, porque la gramática completa los necesita.
- La columna derecha de Miller enseña el árbol de un directorio y la ficha de un
  binario, para no quedar vacía. Imágenes y visores externos llegan en la 3.
- Se guarda el estado al salir (`ZZ`), porque las pestañas y las marcas son de esta fase.

## Fase 2: operar

- **Tras un operador el cursor queda en el primer fichero del rango**, como en Vim.
- **Con nombre de registro** se escribe también en el registro sin nombre, como en vifm.
- **`p` mueve lo cortado y copia lo copiado.** Una vez pegado lo cortado, el
  registro apunta a su nuevo sitio, y otro `p` lo copia.
- **`.`** repite `d`, `D`, `p`, `P`, `al` y `rl`, pero no `y`, como Vim. Una selección
  visual se repite por su tamaño.
- **Marcados que el filtro oculta:** `dd` se niega, para no borrar a ciegas.
- **Teclas tras una operación** esperan a su resultado hasta 250 ms desde que
  empezó, para que `ddp` y `dd.` actúen sobre la lista ya cambiada.
- **Una pregunta solo se abre sola** si no se ha tecleado nada desde que se lanzó
  la operación; si no, avisa. Así una tecla que iba a otra cosa no responde por ti.
- **`u` con una operación en marcha** se rechaza: no estaría claro qué deshacer.
- **Si no se puede deshacer** porque algo ha cambiado, el paso se conserva.
- **Lo que vuelve de otro disco es otro fichero** (otro inodo). Los demás pasos de
  deshacer lo reconocen si estaba como lo dejaron. Lo que hay dentro de un
  directorio que hizo ese viaje no se sigue: ese paso se rechaza sin tocar nada.
- **Deshacer una copia** la manda a la papelera con un nombre propio, para que los
  pasos anteriores encuentren libres los suyos.
- **Un trabajo con conflictos sin resolver** deja pasar a los demás de su disco.
- **`cw` con varios ficheros** llega en la fase 4. En la fila, los bytes que no son
  UTF-8 se ven como `�` y se conservan.
- **Mover a otro disco un árbol con directorios de solo lectura:** si son del
  usuario, se les da permiso de escritura para borrarlos, con la copia ya en el
  disco. Si alguno es de otro, ni root toca sus permisos: se conserva el original
  entero y se avisa.
- **Vaciar la papelera:** en la fase 2, con `D` dentro de `Trash/files`, que borra
  también las notas. `:trash empty` llega en la 3 con la línea de órdenes; el
  usuario ha pedido expresamente que no falte.
- **`trash = false`** hace que `d` pregunte y borre para siempre. Lo sobrescrito va
  siempre a la papelera.
- **`dd` dentro de la papelera** se rechaza: allí se borra con `D`.
- **Salir con trabajos en marcha** pregunta, los cancela y espera hasta 2 s a que
  se borren los temporales.

## Fase 3: línea de órdenes

- **`:!` usa `/bin/sh`**, no `$SHELL` como vifm: las reglas de comillas tienen que
  ser conocidas. Los alias del shell no se cargan en ninguno de los dos casos.
- **Las macros no se pegan en el texto de la orden.** Cada nombre viaja en una
  variable `FERRUXE_n` y la orden solo la referencia, así que no se ejecuta
  aunque se malinterpreten las comillas.
- **Se rechazan las macros donde un nombre se volvería a evaluar:** junto a
  `eval`, `let`, `[[`, `((`, `` ` ` ``, `<<`, en comentarios, como programa de
  `sh -c` o de un intérprete, y con `ssh`, `su`, `watch`, `parallel`, `tmux` y
  `trap`. vifm las acepta.
- **Dentro de `sh -c '…'`** las macros funcionan: el segundo shell hereda las
  variables.
- **Límite:** un programa que interpreta sus argumentos como código por su
  cuenta (`sed 's/x/%c/'`, `awk`, un script propio) queda fuera de esta garantía.
- **Líneas partidas:** una orden con `\` al final de una línea no admite
  macros: el shell borra ese par antes de leer y puede ocultar un `sh -c`.
- **Tuberías hacia un intérprete:** `echo %f | sh` se rechaza, igual que con
  `$SHELL`, `bash -s` o `python3` sin programa propio: leería los nombres como
  órdenes. Las formas indirectas (`| (sh)`, `x=sh` y luego `| $x`, `| xargs sh -c`)
  no se pueden detectar todas y entran en el límite anterior.
- **Nombres que empiezan por `-`** se pasan como `./-nombre`, como vifm.

- **Órdenes de usuario:** si la definición empieza por `:` o por el nombre
  completo de una orden propia (como `mkdir %a | cd %a`), es de ferruxe; si no,
  es de shell, como en vifm. `%a` se sustituye antes de analizar, así que
  `mkcd a b` crea dos directorios.
- **Atajos con `:`:** `":sync %c"` se ejecuta sin necesidad de `<cr>`, como en
  el ejemplo de la especificación. Si lleva teclas (`":mkdir<space>"`), se
  teclean y la línea queda abierta.
- **`focus other|left|right`** no está en la lista de órdenes, pero sí en el
  ejemplo de `[keys.normal]` de la especificación.
- **Las órdenes de una línea van en orden:** `mkdir a | cd a` espera a que el
  directorio exista. Si una falla, no se ejecutan las siguientes.
- **`:filter` oculta lo que coincide** y `:filter!` lo deja, como vifm. La tecla
  `=` sigue dejando lo que coincide.
- **`:!` se detiene si la orden falla**, para que el error se pueda leer.
- **`%m`** muestra la salida en una ventana (hasta 1 MiB). **`%u`** abre una lista
  sobre la que se opera, como la vista personalizada de vifm (fase 7).
- **`:trash empty`** vacía la papelera del usuario y la propia del disco en el
  que estás, tras confirmar. No se puede deshacer y los registros olvidan lo
  que había en ellas. `:empty` hace lo mismo, como en vifm, y solo se acepta
  escrito entero.

## Arreglos a la fase 2 encontrados en la 3

- **La cola no respetaba el orden** si tardaba en saber qué disco usa una
  operación: la siguiente podía adelantarla. Ahora espera.
- **Disco casi lleno:** un fichero que cabía podía fallar porque otro grande
  ocupaba el sitio mientras se copiaban a la vez. El que falla por falta de
  espacio se reintenta una vez, solo, al final.

## Dependencias añadidas a las sugeridas

- `regex`: el filtro `=`. `jiff`: fechas en la zona horaria local.
- `two-face`: las sintaxis de `bat`; `syntect` por sí solo no conoce TOML ni TypeScript.
- `signal-hook`, `unicode-width` y `unicode-segmentation`.

## Importador de vifmrc

- **I-01:** la especificación habla de 5 marcas (`b h t m D`), pero
  `docs/reference/vifmrc` tiene 10. La fase 3 importará las 10
  (`b h t m D r d R p w`), con el visto bueno del usuario.

### Buscador difuso

- **`Ctrl-v`** va al fichero y lo deja marcado, como `t`, y cierra el buscador.
  Las marcas son de un directorio, así que no se pueden marcar varios
  resultados de sitios distintos.
- **`.gitignore`** se aplica dentro de un repositorio de git, como en `rg` y
  `fd`. `Ctrl-h` quita a la vez todos los filtros: ocultos, `.gitignore` e
  `.ignore`. Los enlaces no se siguen.
- **Llegar al resultado:** si el fichero está oculto, el panel pasa a mostrar
  ocultos; el filtro `=` se quita.
- **`Ctrl-h`** alterna ocultos en el buscador, así que ahí no borra: para eso
  está la tecla de borrar.
- **Límite:** se enseñan los 1000 mejores resultados; el título dice cuántos
  coinciden y `Ctrl-q` abre una lista con esos 1000.
- La búsqueda sigue la sintaxis de `fzf` (`^`, `$`, `!`, `'`),
  que trae `nucleo-matcher` (MPL-2.0).

### Apertura y vista previa

- **Qué patrón es cada cosa:** con `/` dentro es un tipo MIME; terminado en `/`
  es un glob de directorios; el resto, un glob sobre el nombre, sin distinguir
  mayúsculas. `*[^/]` es «cualquier fichero», como en vifm.
- **Tipo MIME:** se mira el contenido (`infer`) y la extensión (`mime_guess`);
  vale cualquiera de los dos.
- **Programa instalado:** se comprueba la primera palabra de `run`. En
  `bash -c '…'` eso es `bash`, como en vifm.
- **`run`** usa las mismas macros que la línea de órdenes, con sus mismas
  garantías. `!!` al principio espera una tecla, `&` al final o `background =
  true` lo lanzan aparte, y `%i` también. `name` es opcional y es lo que enseña
  `:file`.
- **Sin regla:** texto al editor y lo demás a `xdg-open`, según el contenido.
- **`:file`** abre un menú con las reglas cuyo programa existe y, al final, la
  salida por defecto. `gb` usa la primera, en segundo plano.
- **Visores:** se deja de leer (y se matan) en cuanto llenan la pantalla. Si el
  programa falta o falla sin escribir nada, se ve la vista previa normal. De
  los colores ANSI se aplican texto, negrita y cursiva; el fondo se ignora y
  las demás secuencias se descartan.

### Imágenes

- **No se pregunta al terminal** qué protocolo entiende: la consulta espera
  hasta 2 s si no hay respuesta y compite con las teclas. Se deduce del entorno:
  kitty y Ghostty, gráficos de kitty; iTerm2 y WezTerm, el de iTerm2; `foot` y
  `mlterm`, sixel; el resto, y dentro de `tmux` o `screen`, medios bloques.
  `[ui] images` (`auto`, `kitty`, `iterm2`, `sixel`, `blocks`, `none`) lo fuerza
  y se lee al arrancar.
- **`libchafa` queda fuera** (`ratatui-image` sin sus funciones por defecto).
- **Límites:** ficheros de hasta 32 MiB y 256 MiB al decodificar; lo demás se
  describe. Formatos: PNG, JPEG, GIF (primer fotograma), WebP y BMP. SVG se ve
  como texto.
- Una regla `[[preview]]` que case con la imagen tiene preferencia.

### Importador

- **Se importan las 10 marcas.** Si una lleva a un fichero, queda su directorio.
- **`if`:** lo que no se puede saber sin ejecutar no se adivina: se salta el
  bloque entero y cada línea va al informe. `||` tampoco se evalúa. Se juzga
  con el entorno y los programas de quien importa.
- **Atajos equivalentes:** se comparan por lo que hacen. Si la tecla de fábrica
  ya lo hace, no se escribe; si es otra tecla, se le asignan las de fábrica.
- **`command`** con un buscador (`term(… fzf …)`) es el buscador propio, y los
  atajos que lo llaman también.
- **`fileviewer` y `filetype`** sin macro de fichero reciben `%c` al final,
  como hace vifm. `%S` pasa a `!!`; `%s` y `%q` se quitan; `FUSE_MOUNT` no se
  traduce.
- **`set classify`** se convierte en `[[icon]]` (`match` o `type`, e `icon` de
  una columna). No hay sufijos ni expresiones regulares.
- **`--write`** escribe entero o nada, y pregunta antes de sustituir; sin
  respuesta es que no.

### Ficheros ocultos

- **`[ui] dotfiles`**, si está escrito, manda al arrancar sobre lo que guardó la
  sesión, como un `set dotfiles` en el `vifmrc`. Sin él se restaura cada panel.
- Al recargar la configuración solo se aplica si su valor ha cambiado, para que
  guardar el fichero por otra cosa no deshaga un `za`.
- **`:set dotfiles`** actúa en el panel activo, como `za`.

## Fase 4: renombrado en bloque

- **Cuándo abre el editor:** `cw`, `cc`, `I`, `A` y `cW` con varios ficheros, y
  `:rename` sin nombre, también con uno, como vifm.
- **Una línea vacía** deja el nombre como está. Ni más ni menos líneas que
  ficheros. No hay comentarios: un nombre puede empezar por `#`.
- **Solo nombres**, sin `/`: no se mueven ficheros a otros directorios. En una
  lista se enseña la ruta, pero la carpeta no se puede cambiar (fase 7).
- **Ante un fallo en la lista** se pregunta si volver a editar lo escrito.
- **Ciclos:** un fichero del ciclo pasa por `.ferruxe-rename-…-nombre`. Si el
  programa muere justo ahí, ese fichero queda con ese nombre, y no se borra solo.
- **Nombres con salto de línea o retorno de carro** no caben en la lista: se
  rechaza la operación. Los que no son UTF-8 van tal cual al editor; si tu editor
  los recodifica, el fichero se renombra a lo que haya guardado.

## Fase 4: archivos comprimidos

- **`Intro` entra** en lugar de aplicar la regla `[[open]]`, aunque el vifmrc
  importado tenga una. `[behavior] archives = false` lo desactiva, y con
  `--choose-file` se elige el archivo.
- **Solo lectura.** Mover hacia fuera sería borrar dentro: se rechaza. Tampoco
  hay órdenes de shell, buscador ni `gb` dentro.
- **Lo que no se enseña:** miembros con `..` o ruta absoluta, lo que cuelga de un
  enlace, dispositivos y tuberías. Los enlaces solo se siguen dentro del archivo.
- **Al extraer** se quitan setuid, setgid y sticky; no se conservan propietario
  ni atributos extendidos. Primero directorios y ficheros, y al final los enlaces.
- **Copiar es extraer** a un directorio oculto junto al destino y moverlo, así
  que hay conflictos, `u` y ningún fichero a medias. Ese temporal puede quedar si
  el programa muere.
- **Vista previa:** un `tar` comprimido de más de 64 MiB no se lista hasta entrar.
  Un índice admite 500 000 miembros.
- **Sin soporte:** `7z`, `rar`, `iso`, y los `zip` cifrados o comprimidos con
  algo que no sea deflate (se listan, pero no se extraen).
- **Dependencias, en Rust puro:** `zip`, `tar`, `flate2`, `bzip2` (con
  `libbz2-rs-sys`), `lzma-rust2` y `ruzstd`.

## Fase 4: comparación

- **Por contenido**, no por tamaño y fecha, para que «igual» sea seguro. Los
  enlaces se comparan por su destino y no se siguen.
- **Un directorio que solo está en un lado** sale una vez, sin lo que contiene.
- **Ocultos:** según el panel activo.
- **`:compare!`** marca; sin `!` no, porque `dd` actúa sobre lo marcado. Desde la
  fase 7, sin `!` abre una lista en cada panel.
- **No entra en archivos comprimidos.** Se listan hasta 10 000 diferencias.

## Fase 5: acordado con el usuario antes de empezar

- **Fluent** y no gettext ni `rust-i18n`: resuelve plurales y género en el
  catálogo, y se traduce sin tocar Rust. Hoy hay unos 350 textos en `src/`.
- **Las teclas de los diálogos cambian con el idioma**, por decisión del usuario.
  Una misma letra puede hacer cosas distintas (`s` sobrescribe en español y salta
  en inglés); lo sobrescrito va a la papelera y `u` lo recupera.
- **Idioma desconocido:** inglés, no español.
- **Manual en español e inglés**; README en los cuatro idiomas, el principal en
  inglés.
- **Licencia MIT**, elegida por el usuario. Se publicará en GitHub, no en
  crates.io.

## Fase 5: idiomas

- **Un error del sistema sin mensaje propio** se enseña con su número, «error 75 del
  sistema», que sirve para buscarlo. Sus palabras llegan siempre en inglés, y no se usan.
- **Lo que dice una biblioteca** tampoco se enseña. Si envuelve un error del disco, se da
  ese; si no, un comprimido «está dañado o incompleto, o ferruxe no sabe leerlo», que no
  siempre se distinguen.
- **La papelera, los trabajos y `:undolist`** guardan datos, no frases: si cambias
  de idioma con el programa abierto, sus títulos cambian también. Los avisos ya
  mostrados (`:messages`) se quedan como salieron.
- **Preguntas:** van en una línea si caben. Si no, se acorta el nombre del fichero
  y nunca lo que advierte.
- **El `config.toml` que escribe el importador** lleva los comentarios en el idioma
  de quien lo ejecuta.

## Fase 5: agujero cerrado en las macros

La prueba aleatoria, repetida cientos de veces, encontró que `$SHELL $x-c %c`
ejecutaba el nombre del fichero si `$x` estaba vacía. Venía de la fase 3. Lo que
desaparece al expandirse podía esconder una opción o un programa. Ahora:

- **Opciones y programas se juzgan sin sus expansiones:** `${x}-c` es `-c` y
  `${x}ssh` es `ssh`. También cuentan las macros vacías, como `%F` o `%c:e`.
- **Tras el nombre de un shell o un intérprete, una variable o un `$( )` sin
  comillas** se tratan como si fueran `-c`. `sh $x %c` se rechaza; `sh "$x" %c`, no.
- **Un programa que sale de un `$( )` sin comillas** no admite macros. Con
  comillas, sí: `"$(command -v cat)" %f`.
- **`{a,b}`** no se admite junto a macros: el shell lo convierte en varias palabras.
- **`\%c`** es lo mismo que `%c`. Antes la barra rompía las comillas de ferruxe.
- **`%a` se sustituye antes de analizar** la orden, así que también se vigila.

## Fase 5: manual, README y licencias

- **Los ficheros del manual se llaman igual en los dos idiomas**, en inglés, para
  poder compararlos.
- **Las capturas del README** las dibuja el propio programa en SVG, sin iconos,
  porque GitHub no tiene la fuente:
  `cargo test --test screens -- --ignored`.
- **Licencias:** todas las dependencias son compatibles con MIT. `nucleo-matcher`
  es MPL-2.0: basta con no cambiar sus ficheros o publicar los cambios. Si algún
  día se reparten binarios, habrá que adjuntar los avisos de las dependencias y de
  las sintaxis de `two-face`; instalando desde el código no hace falta.

## Fase 6: binarios y paquete

- **Binarios estáticos con musl:** uno por arquitectura vale para cualquier
  distribución. Es algo más lento que con glibc, pero cumple las metas (`BENCH.md`).
- **Sin compilación cruzada:** GitHub tiene máquinas ARM64, y así las pruebas también
  se ejecutan allí.
- **`examples/notices.rs`** escribe `THIRD-PARTY.txt` con los textos que trae cada
  dependencia. Las que no traen el suyo son todas MIT; se pone el texto normal con
  sus autores, y si algún día una no es MIT, falla. La biblioteca de Rust va aparte,
  en `RUST-LIBRARY.html`.
- **`self_cell`** es Apache-2.0 o GPL-2.0, a elegir: se usa con Apache-2.0.
- **La release queda en borrador**, para mirarla antes de que la vea nadie.
- **La suma del `PKGBUILD` son ceros** hasta que exista la etiqueta: así `makepkg`
  falla en vez de aceptar cualquier cosa, como haría con `SKIP`.

## Órdenes de shell desactivadas por defecto

Antes de la fase 7. La especificación está en las secciones 8 y 9.

- **Qué es «tecleado»:** una línea es de la configuración solo si todas sus teclas,
  con el `<cr>`, salen de un atajo. Una tecla del usuario, el historial o el
  autocompletado la convierten en tecleada, aunque lo pida un atajo: traen texto
  que la configuración no dice.
- **Los argumentos de un atajo** (`":paquete x y<cr>"`) son del usuario pero
  escritos en su configuración: siguen siendo código, como antes.
- **`%a` como datos**, como los nombres de `%f`: lo que empieza por `-` llega como
  `./-…`. Con `shell = false` no se pueden teclear opciones; van en la definición.
- **`%a` se rechaza también** donde los nombres no: como programa, detrás de
  `sudo`, `doas`, `nice`, `setsid`, `stdbuf` o `xargs`, y pegado a `-` o `+` en un
  shell o un editor (`vim "+grep %a"` ejecuta como shell lo tecleado). Si solo
  estorba lo tecleado, el aviso dice que se pone `shell = true`.
- **Límite:** lo que interpreta sus argumentos por su cuenta (`awk`, `make`, un
  lanzador no listado o con sus propios argumentos, como `sudo -u otro`).
- **`:help` sigue listando `:shell`;** el autocompletado y la ayuda de teclas, no.

## Fase 7: listas

Lo que la sección 14 de la especificación no dice.

- **Las listas sobreviven a salir de ellas**, al revés que en vifm: `Ctrl-o` vuelve.
  Viven en memoria hasta cerrar, y se olvidan cuando ningún panel ni historial
  las nombra. La pestaña que abre `T` comparte la lista: `zd` en una se ve en la otra.
- **`zd` no se deshace** con `u` ni se repite con `.`: no toca el disco.
- **Si falta uno de los elegidos** no se toca ninguno. Lo comprueba el motor justo
  antes de empezar, no el panel. `yy` no lo comprueba, porque no toca nada; el
  pegado avisa entonces, como en un directorio.
- **Nombres repetidos:** se pregunta en `p`, `P`, `al`, `rl`, `F5`, `F6`, `:copy` y
  `:move`. El sí numera; el no lo cancela todo. Lo que ya había en el destino sigue
  siendo un conflicto normal.
- **Renombrar en bloque** un directorio y algo de dentro se rechaza: la segunda
  ruta dejaría de existir a medias.
- **`ga`, `yd` y `Alt-i`** usan el directorio real del fichero bajo el cursor;
  `%d`, `:cd` relativo y el shell, el de origen.
- **`:compare`:** «este panel» es el activo. Lo que no se puede leer sale en los
  dos lados con `?`. Dentro de una lista se rechaza: no es un directorio.
- **Límites de `%u`:** 10 000 ficheros y 16 MiB de salida. Pasado eso, el título
  dice «recortada».
- **La vigilancia** solo mira los directorios de las filas en pantalla: una lista
  puede tocar miles y el sistema limita cuántos se vigilan.
- **Lo que renombra otro programa** se sigue por los avisos del sistema, en tandas de
  150 ms, y solo si al acabar la tanda el nombre viejo ya no existe y el nuevo sí.
- **Límite:** si un editor tarda más que una tanda entre apartar el original y escribir
  el nuevo, la fila puede quedarse con la copia de seguridad.
- **Si se pierden avisos** en una tanda, no se sigue ninguno de ella: podría faltar un
  paso, y la fila acabaría en otro fichero.
- **Mientras ferruxe renombra unos ficheros**, no se hace caso de los avisos sobre ellos:
  la lista los sigue al terminar, y hacerlo dos veces la dejaría cruzada.
- **Si la lista se lee antes de que llegue el aviso** (al volver de `:!mv`, por ejemplo),
  la fila falta un instante. Al llegar vuelve a su sitio con su marca y, si no te has
  movido, con el cursor.
- **Si otro fichero toma el nombre de uno marcado** de la lista, la marca no pasa a él.
  Si el que llega no estaba en la lista (guardar con un temporal), todo queda igual.

## Fase 7c: no salir de una carpeta

Lo que la sección 9 de la especificación no dice.

- **Quién decide:** los hilos que leen el disco y el motor, con la ruta real. `core`
  solo contesta por el texto cuando la carpeta está justo encima de la ruta real del
  límite, donde no puede haber enlaces.
- **Un `confine` que no se puede leer** cuenta como incorrecto: si un error de sintaxis
  del fichero lo tapa, o está escrito fuera de `[behavior]`, ferruxe no arranca. Si es
  el fichero entero lo que no se puede leer, al recargar se conserva el límite; al
  arrancar se abre con los valores de fábrica y un aviso, porque no se sabe que hubiera
  uno. Con `--config` no se abre.
- **El fichero de `--config`** solo impide arrancar si no se puede leer o no es TOML
  válido; una clave repetida tampoco lo es. Un valor incorrecto o un tema con errores
  avisan, como siempre: se sabe qué falta y el resto se aplica.
- **Los errores de TOML** los da la biblioteca en inglés y con más detalle del que ayuda.
  Se agrupan por lo que hay que corregir, en los cuatro idiomas; uno desconocido dice «no
  es TOML válido» con su línea. Si una versión nueva cambia sus textos, falla una prueba.
- **Si el fichero de `--config` desaparece** con ferruxe abierto, se avisa y se conserva
  el límite. Si desaparece el de siempre, no hay configuración y tampoco límite.
- **Abrir, ver, editar y `:file`** esperan a que un hilo mire adónde lleva el
  fichero. Sin `confine` no hay ese paso.
- **Un sitio que no se puede comprobar** (sin permiso para leer su carpeta, por ejemplo)
  no se toca: el aviso da el error del sistema y no «fuera del límite».
- **Qué es una papelera**, para traer ficheros de fuera: la de `HOME` y las de la raíz de
  otros discos, por su ruta real. Que un registro diga «esto está en la papelera» no
  basta, porque `state.toml` se puede editar.
- **`:trash empty` pregunta** antes de saber si hay papeleras dentro; si no hay, lo
  dice después y no borra nada. Los registros conservan lo que sigue en las de fuera.
- **`3h`** sube como mucho hasta el límite, y el cursor queda en la carpeta de la que se
  viene.
- **Un enlace** en una ruta que se completa con Tab no se ofrece si lleva fuera.
- **`,o` hacia fuera** no mueve el otro panel, pero sí pasa el foco a él, como con una
  carpeta que no se puede leer.
- **Los paneles que pasan al límite** se guardan así al salir: quitar `confine` no los
  devuelve a donde estaban. Las marcas y los registros de fuera sí se conservan.

## Fase 8: Claude al lado

Lo que la sección 15 de la especificación no dice.

- **`rmcp`** no se usa porque obliga a `tokio`. Claude Code 2.1.358 prueba
  `server/discover` y, con el error `-32601`, sigue con `initialize`. Si una versión
  futura lo abandona, hay que cambiar a `rmcp`.
- **Las páginas de Claude (*artifacts*)** son un servidor de fábrica que se salta
  `--strict-mcp-config`: se apagan con `--settings`. Comprobado con el de verdad: solo
  quedan `Skill` y las ocho herramientas de ferruxe.
- **`!` en Claude Code** da un shell al usuario, y no hay ajuste para quitarlo.
  `:claude` funciona también con `shell = false`: lo teclea el usuario en otro programa,
  como el `:!` de su editor. El manual lo dice.
- **Quién gana:** una tecla del usuario mientras se mira en el disco lo que ha pedido
  Claude abandona ese cambio. El disco tiene 30 s para contestar.
- **Las marcas que ha puesto Claude** las puede cambiar o quitar él, si están justo como
  las dejó. En cuanto el usuario toca una, son del usuario.
- **`find`** hace cuatro búsquedas a la vez como mucho y admite `limit`. Un patrón en
  minúsculas vale también para mayúsculas.
- **La carpeta de prácticas** se conserva, con un aviso, si tiene algo que no es de
  ferruxe.
- **El modelo** de `[claude] model` vale solo aquí. El nombre no se valida contra una lista,
  que envejecería; solo que no pueda pasar por una opción. Desde el final de la fase 8b, sin
  esa clave se pregunta.
- **Las teclas van en las respuestas** de `show_list` y `mark`, sacadas de la tabla del
  usuario. Haiku 5.5 las decía de memoria: que `dd` marca, o que `p` confirma un borrado.
  También tomaba «aquí» por la carpeta donde arranca Claude Code, y las instrucciones lo
  aclaran. Con eso acierta en lo que se le pide, aunque Sonnet 5.6 explica con menos fallos.
- **El cursillo pide un «vale» por lección.** Con Claude Code 2.1.358, una explicación
  escrita justo antes de llamar a `wait` llegó siempre como resumen de razonamiento y no
  como mensaje (en las ocho pruebas): el usuario no sabría qué pulsar. Lo que cierra un
  turno sí se ve.
- **El sí a la pregunta** se guarda en el momento, aunque se salga con `ZQ`.
- **`:claude off`** gana a un `:claude` que aún se esté abriendo.
- **`[claude] open`** solo admite `%s` una vez, suelto y sin comillas: así las rutas
  llegan enteras sin que el shell las vuelva a leer.
- **Mudarse** es arrancar otro ferruxe dentro del multiplexor y esperar debajo a que acabe:
  así el de antes sigue entero si algo falla, y la terminal vuelve al shell al salir. Lo que
  había lo restaura el propio ferruxe, no Claude: es inmediato y los nombres no salen de la
  máquina. No viajan los avisos anteriores ni lo que repite `.`.
- **Al mudarse, `u` tiene las mismas garantías:** cada paso comprueba, como siempre, que el
  fichero es el que dejó.
- **El tmux de la mudanza** lleva servidor propio (`-L`): en uno ya abierto, ferruxe
  heredaría el entorno de otro momento.
- **El zellij de la mudanza** empieza bloqueado, porque de fábrica `Ctrl-q` lo cerraría
  todo, y sin su bienvenida, que taparía ferruxe. Necesita `--layout-string` (0.44.1). Las
  opciones `--show-…` que no conozca no se le pasan.
- **zellij** se queda de fábrica con `Ctrl-q` (y se cierra), `Ctrl-o` y `Alt-i`. No se
  cambian los atajos: el manual y el cursillo explican `Ctrl-g`.

## Fase 8b: Claude dentro de ferruxe

- **`pidfd_open`** (Linux 5.3 o posterior) avisa de que el programa ha acabado sin esperar
  a ciegas ni confundir su número con el de otro proceso.
- **El único `unsafe`** está en `claude/pty.rs`: entre `fork` y `exec` hacen falta `setsid`
  y hacer del pseudoterminal la terminal de control. Solo llama a funciones que se pueden
  llamar ahí.
- **Las secuencias de texto** (OSC) de más de 1,4 MiB sin acabar se cortan antes de
  `vt100`, que las guardaría enteras en memoria. Es lo que ocupa 1 MiB en base64.
- **Cada tecla es de quien tenga el foco cuando le toca**, y no cuando se pulsa: así
  `Ctrl-w l` y lo que se teclee detrás llega entero aunque la interfaz vaya con retraso.
- **Un atajo de `[keys]` no escribe en Claude.** Si lleva a su recuadro, lo que le quede por
  hacer se pierde: eran órdenes para los ficheros.
- **`Ctrl-w l` en Visual** deja Visual si va a otro panel, porque la selección es de este. Si
  va a Claude, la conserva.
- **`Ctrl-w f` y `Ctrl-w b`** no cuentan como última orden del cursillo, ni `Alt-c`.
- **`Ctrl-w h` desde Claude** con un solo panel vuelve a ese panel, sea el que sea.
- **Los avisos de ferruxe** se borran al teclear en Claude, menos los errores, que se quedan
  hasta que se vuelve a los ficheros.
- **Al acabar Claude Code**, bien o mal, ferruxe deja de escuchar aunque antes se hubiera
  escrito `:claude on`: quien se conectaba era él.
- **Con el foco en los ficheros**, sus teclas no cierran un recuadro terminado con error: lo
  hace `Alt-c`, o la primera tecla al entrar en él.
- **`:claude curso` con Claude ya abierto** enseña el recuadro y dice qué escribirle. No lo
  escribe ferruxe: podría caer en medio de otra cosa.
- **Al salir**, ferruxe espera como mucho 2 s a que Claude Code se cierre, a la vez que a las
  operaciones.
- **«Claude trabaja»** sale cuando su pantalla lleva más de 1 s cambiando, no antes: un
  cambio suelto, como quitar el cursor al perder el foco, no es trabajo.
- **Lo que se teclea en Claude** pone a cero esa cuenta. Si no, escribir un rato y esconder
  el recuadro diría que Claude espera.
- **Terminado con error y escondido**, arriba dice «Claude te espera»: nadie ha leído por qué.
- **Un atajo que empieza por la tecla de `toggle`** no llega a usarse, y se avisa de todos,
  también de los que tienen más teclas detrás.
- **El base64 del portapapeles** se descodifica con una función propia de veinte líneas, como
  ya se codificaba: no compensa otra dependencia. Lo que no sea base64 se ignora entero.
- **`claude_window` queda fuera de la revisión** de `state`: si contara, esconder el recuadro
  despertaría a `wait` en mitad de un ejercicio.
- **Las teclas de `claude_window`** van con el nombre que sale en el marco (`Alt-c`), y no
  con la notación de Vim: son las que Claude le dice a la persona.
- **El selector de modelo es de ferruxe** y no el `/model` de Claude Code, que se puede abrir
  al arrancar y admite descripciones propias (`modelPicker`). Pero al aceptar con `Intro`
  guarda el modelo en `~/.claude/settings.json` para todas las sesiones nuevas (comprobado
  con 2.1.358), y no puede salir a la vez que empieza el cursillo.
- **Los nombres `haiku`, `sonnet` y `opus`** son alias: Claude Code pone la última versión de
  cada uno. Fable no sale: es para trabajos largos y según el plan se cobra aparte. Quien lo
  quiera tiene `model = "fable"`.
- **Para qué sirve cada modelo** sale de la descripción de Anthropic, no de haberlos medido
  usando ferruxe.
- **Lo elegido se guarda al momento**, como el permiso, y no al salir: dos sesiones abiertas
  no se pisan, y gana lo último que se eligió. Se guarda también si se sale con `ZQ`.
- **El saludo va en `companyAnnouncements`** y no en un *hook*, que saldría con «SessionStart
  says:» delante. No va en las líneas del logo, porque Claude Code no lo permite.
- **El cursillo se llama `/ferruxe:course`** en todos los idiomas, porque las órdenes de Claude
  Code están en inglés. Al abrir Claude se quita el de antes, `cursillo`, de la carpeta de
  estado: si no, saldrían los dos.
- **El saludo recuerda solo `Ctrl-o`**, y manda preguntar por las demás teclas: Claude las lee
  en el manual, y así están en un solo sitio. Salen de la documentación de Claude Code.
- **La mudanza a un multiplexor** se quedó sin uso en esta fase y a propósito. La fase 8c la
  recoge en `multiplexer/travel.rs` y la separa de `:claude`.
- **Con `[claude] open`**, si la ventana no se abre, ferruxe sigue escuchando como antes: ahí
  se puede conectar a mano otro Claude Code.
- **Si Claude Code quita la pantalla completa** (`CLAUDE_CODE_NO_FLICKER`), el modo clásico
  también cabe en el recuadro, pero sin historial: `vt100` se usa sin él.

## Fase 8c: al lado y en un multiplexor

Comprobado con tuios 0.13.3, zellij 0.46.2, tmux 3.8a y nvim 0.13.0.

### Al lado

- **`--workspace new` no existe en tuios 0.13.3:** quiere un número. Se pide `new`, como dice
  la sección 17, y si tuios rechaza esa opción se usa el primer espacio vacío que dé
  `list-workspaces`. Si no hay ninguno, la ventana se abre en el espacio actual.
- **Nombres que no son UTF-8.** tmux los pasa enteros; zellij los rechaza y tuios los cambia.
  Para esos dos, si alguna ruta o el directorio no lo es, las palabras van escritas en ASCII
  y las deshace el `printf '%b'` del `/bin/sh` que ya se usaba.
- **Un directorio con `#` en tmux** va por el mismo camino: tmux ejecutaría lo que hubiera en
  un `#( )` de `-c`.
- **Nombres con un salto de línea** se abren siempre en un nvim nuevo sin `--listen`: el
  `--remote` de nvim los corta y pierde los que van detrás.
- **`o` abre lo que no sea un fichero normal** solo si es un enlace que lleva a uno. Lo demás
  se salta, como los directorios. Un enlace roto o una tubería avisan con el texto de `F4`.
- **Un directorio marcado y ficheros suyos:** se abren los ficheros. El recorte de lo que
  está dentro de otra cosa marcada es de `yy`, para no copiar dos veces.
- **`o` deja las marcas quitadas y el cursor en el primero**, como `yy`.
- **Dentro de un comprimido**, `o` abre solo el fichero del cursor, como `<cr>`: la cuenta y
  las marcas no valen ahí.
- **`O` abre un nvim sin `--listen`:** el de al lado es el de `o`.
- **La clave `nvim`** va delante de `editor`, y se fía del usuario: lo que ponga ahí es Neovim
  se llame como se llame. `lvim` se reconoce solo, porque es un script que acaba en
  `exec nvim … "$@"`.
- **Si está instalado lo dice `sh`** con `command -v`, porque solo él sabe qué palabra de la
  orden es el programa (comillas, `~`, variables). Lo que solo tiene el shell no cuenta. Al
  usar toda la pantalla, esa pregunta va en el mismo script que lanza el editor, y la interfaz
  no espera.
- **Un editor que termina con error no abre el siguiente:** `:cq` lo hace a propósito, y al
  lado no se sabe cómo ha acabado.
- **Al nvim de al lado se le habla con la orden entera**, con sus opciones, y no solo con su
  primera palabra: si no, `env NVIM_APPNAME=x nvim` llamaría a `env`. Comprobado con `-p`,
  `-R`, `-O`, `-c` y `+3`.
- **Los `o` van de uno en uno.** Si el nvim de al lado está arrancando, el segundo espera a
  que escuche, 3 s como mucho. La interfaz no espera nunca.
- **El socket de nvim**, sin `$XDG_RUNTIME_DIR`, va con el estado guardado. Si no cabe en los
  107 bytes de una dirección, cada `o` abre un panel.
- **El nombre de la pestaña** es el del programa, sin nada más que letras, cifras, `.`, `_` y
  `-`: los multiplexores leen otras cosas en él.
- **GNU screen dentro de zellij** no se distingue de zellij, porque screen no dice qué
  terminal tiene. Ahí `o` abre un panel de zellij.

### La mudanza

- **Cómo sabe el de antes si el otro sigue vivo.** El nuevo borra el fichero del equipaje y
  se queda con un cerrojo (`flock`) sobre él. Al volver, el de antes prueba a cogerlo: si no
  puede, sigue abierto y dice cómo volver.
- **El nuevo borra el fichero cuando ya está listo**, no al leerlo. Si su configuración falla
  antes, el de antes lo sabe y sigue.
- **En tuios se espera a que llegue antes de enseñar la sesión**, 10 s como mucho: si no,
  un fallo dejaría una sesión vacía en la pantalla.
- **Si `attach` falla en menos de 5 s**, se cierra la sesión nueva y sigue el de antes. No
  cuenta como fallo una señal ni una terminal que ya no existe: es la conexión perdida.
- **El motivo de un fallo** es la primera línea que el multiplexor escriba en su salida de
  errores, que se guarda en memoria mientras dura.
- **Las variables de un multiplexor de más afuera** se quitan al llamar al nuevo. Si no, tmux
  se niega a abrirse.
- **Cómo volver, al llegar, no lo quita otro aviso**, solo una tecla. Tampoco los de no poder
  mudarse ni el de SSH, que ocupan las líneas que necesiten. Los que lleguen mientras tanto
  se leen en `:messages`.
- **Las carpetas de prácticas del cursillo viajan** con sus pestañas, y las borra el nuevo.
- **Con una orden a medias** (Visual, `:`, renombrar) cuando el multiplexor está listo, no se
  muda: «no se ha hecho nada».

- **El tamaño de la terminal se mira en cada vuelta del bucle**, sin esperar al aviso de
  crossterm. Un multiplexor cambia el del panel varias veces seguidas al abrirse y ese aviso
  se perdía: 13 de 200 mudanzas a tuios se quedaban en «Terminal pequeña». Ahora, 0 de 200.
- **La sesión de tuios se cierra unos milisegundos después de volver a la terminal:** primero
  se suelta el cliente, porque al revés tuios diría que lo han matado.

- **zellij apunta el nombre de sus sesiones en la caché del `HOME`** (`~/.cache/zellij`). Desde
  otro `HOME` solo se ve un código y la orden para volver no la encuentra. Con el uso normal
  no pasa; con `scripts/sandbox.sh` sí, y por eso da él la orden buena al soltarse.

### Claude y SSH

- **Qué conversación sigue lo dice Claude Code** con un *hook* `SessionStart` (0.2.1): `/clear`
  y `/resume` cambian de conversación, y ferruxe solo sabía con cuál se abrió. Comprobado con
  2.1.358 y una API simulada: que exista su `transcript_path` coincide con que se pueda
  reanudar, también tras `/clear` sin decir nada, `/effort` o `/rename`. Los *hooks* del
  usuario se siguen llamando.
- **El fichero del *hook* se lee y se borra en el hilo del pseudoterminal**, cuando Claude Code
  ya se ha cerrado: antes podría cambiar, y la interfaz no toca el disco.
- **Una conversación sin nada dicho no se reanuda**, porque Claude Code no la guarda y daría
  un error. Si el *hook* no ha dicho nada, porque el usuario los tiene apagados o porque
  Claude Code sigue en su bienvenida, ferruxe la da por empezada con un `Intro` en el
  recuadro, o con el cursillo, y solo si Claude Code está conectado: en la bienvenida y al
  preguntar por la confianza en la carpeta todavía no lo está.
- **Lo que queda sin cubrir:** con los *hooks* apagados, `/clear` vuelve a la conversación de
  antes, y un `Intro` en un aviso sin decir nada después da el error, como en la 0.2.0.
- **Tras mudarse, el foco queda en los ficheros**, y el recuadro escondido sigue escondido.
- **`Claude está abriéndose`** cuenta como trabajando: no se muda.
- **Si la mudanza falla**, Claude ya se había cerrado: se vuelve a abrir con su conversación.
- **El aviso por SSH** espera a que no se esté escribiendo ni en Claude, para que se lea. No
  sale al deshacer ni al vaciar la papelera.
- **Las respuestas sobre Claude** (el permiso y el modelo) se escriben antes de salir. Antes
  podían perderse si se salía en el mismo instante.
