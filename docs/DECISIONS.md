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
- **`editor`** no tiene valor por defecto: se usa `$VISUAL`, `$EDITOR` o `vi`.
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

## Dependencias añadidas a las sugeridas

- `regex`: el filtro `=`. `jiff`: fechas en la zona horaria local.
- `two-face`: las sintaxis de `bat`; `syntect` por sí solo no conoce TOML ni TypeScript.
- `signal-hook`, `unicode-width` y `unicode-segmentation`.

## Importador de vifmrc

- **I-01:** la especificación habla de 5 marcas (`b h t m D`), pero
  `docs/reference/vifmrc` tiene 10. La fase 3 importará las 10
  (`b h t m D r d R p w`), con el visto bueno del usuario.
