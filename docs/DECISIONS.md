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

## Dependencias añadidas a las sugeridas

- `regex`: el filtro `=`. `jiff`: fechas en la zona horaria local.
- `two-face`: las sintaxis de `bat`; `syntect` por sí solo no conoce TOML ni TypeScript.
- `signal-hook`, `unicode-width` y `unicode-segmentation`.

## Importador de vifmrc

- **I-01:** la especificación habla de 5 marcas (`b h t m D`), pero
  `docs/reference/vifmrc` tiene 10. La fase 3 importará las 10
  (`b h t m D r d R p w`), con el visto bueno del usuario.
