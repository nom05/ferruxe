# Primeros pasos

## La pantalla

Al arrancar verás tres columnas: el directorio de arriba, el actual y la vista
previa de lo que hay bajo el cursor. Debajo está la barra de estado, que dice el
modo, los permisos, el dueño y el tamaño. La última línea es para los avisos y,
a la derecha, para la orden que llevas a medias.

En terminales de menos de 100 columnas desaparece la primera columna, y por
debajo de 70, también la vista previa.

## Moverse

- `j` y `k` bajan y suben. `5j` baja cinco.
- `l` entra en un directorio o abre un fichero. `h` sube al directorio de arriba.
- `gg` va al principio y `G` al final.
- `fx` salta al siguiente fichero que empieza por x, y `;` repite el salto.
- `/` busca en todo el árbol.

## Copiar un fichero

1. Pon el cursor en él y pulsa `yy`.
2. Ve al directorio de destino.
3. Pulsa `p`.

Con `dd` en lugar de `yy`, se mueve. Para actuar sobre varios, `3yy` coge tres;
`V` empieza una selección que se amplía con `j` y `k`; y `t` marca ficheros
sueltos.

Si te equivocas, `u` lo deshace.

## Si no recuerdas una tecla

Pulsa la primera y espera: a los 300 ms aparece una ventana con lo que puede
seguir. `:help` lista las órdenes.

## Salir

`ZZ` sale y guarda la sesión: pestañas, marcas, registros e historiales. `ZQ`
sale sin guardarla.
