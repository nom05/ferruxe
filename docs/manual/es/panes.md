# Paneles, vistas y pestañas

## Las vistas

- **Miller**, la de arranque: directorio de arriba, actual y vista previa. Se
  elige con `,M`.
- **Dos paneles**, con `M`: dos directorios independientes, cómodos para copiar.
- **Un panel**, con `<c-w>o`. `<c-w>v` vuelve a dos.

La vista de arranque se cambia con [`view`](configuration.md).

## Trabajar con dos paneles

`<tab>` cambia de panel. `<f5>` copia al otro y `<f6>` mueve. `<a-i>` lleva el
directorio actual al otro panel (en una [lista](lists.md), el del fichero), y
`<c-u>` los intercambia. El separador se mueve
con `-` y `_`: cada pulsación son cinco columnas, y admiten contador.

## La vista previa

`w` la muestra o la oculta. Enseña:

- texto con colores, solo lo que cabe en la pantalla;
- el árbol de un directorio, con dos niveles;
- la lista de un archivo comprimido;
- imágenes PNG, JPEG, GIF, WebP y BMP;
- el tipo, el tamaño y las fechas de lo demás.

Se le añaden programas con las [reglas `[[preview]]`](configuration.md#reglas-de-vista-previa).

## Imágenes

Se dibujan con el protocolo de la terminal: el de kitty en kitty y Ghostty, el de
iTerm2 en iTerm2 y WezTerm, y sixel en foot y mlterm. En las demás, y dentro de
tmux o screen, se usan medios bloques de color. Si tu terminal admite más de lo
que ferruxe supone, indícalo con [`images`](configuration.md) y reinicia.

No se dibujan imágenes de más de 32 MiB.

## Pestañas

`T` abre una pestaña, `Q` la cierra, y `H` y `L` cambian de una a otra. Cada una
tiene sus paneles y su vista. Cerrar la última sale del programa.

## Ordenar, filtrar y ver lo oculto

- `S` abre el menú de orden. `r` lo invierte. En una [lista](lists.md) está además
  el orden original.
- `=` deja solo lo que coincide con lo que escribes. Es una expresión regular,
  distingue mayúsculas solo si las usas, y se olvida al cambiar de directorio.
- `za` muestra u oculta los ficheros ocultos del panel activo. Para fijar cómo se
  arranca, usa [`dotfiles`](configuration.md).

## Marcas

`ma` guarda el sitio en que estás y `'a` vuelve a él. Valen las letras de la a a
la z, también mayúsculas. `:marks` las lista. Las marcas fijas se escriben en la
[configuración](configuration.md#marcas).
