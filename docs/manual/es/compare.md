# Comparar directorios

## Cómo se usa

1. Pon un directorio en cada panel.
2. Escribe `:compare`.

Sale una lista de lo que sobra, falta o difiere. `<cr>` va al fichero y `<esc>`
cierra la lista.

`:compare!` además marca las diferencias en los dos paneles, para actuar sobre
ellas. Recuerda que `dd` actúa sobre lo marcado. `<esc>` quita las marcas.

## Qué se compara

- Se lee el contenido, no solo el tamaño y la fecha. Con mucho que leer, tarda.
- De los enlaces se compara a dónde apuntan.
- Un directorio que solo está en un lado sale una vez, sin lo que contiene.
- Los ocultos cuentan si se ven en el panel activo.
- No se entra en los archivos comprimidos.
- La lista llega a 10 000 diferencias.
