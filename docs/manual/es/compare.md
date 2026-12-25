# Comparar directorios

## Cómo se usa

1. Pon un directorio en cada panel.
2. Escribe `:compare`.

Cada panel pasa a ser una [lista](lists.md) con sus diferencias: `+` es lo que solo
está ahí, `≠` lo que difiere y `?` lo que no se ha podido leer. `dd` en un lado no
toca el otro. Con `gh` se sale de la lista. Un panel sin diferencias se queda como
estaba.

`:compare!` no abre listas: marca las diferencias en los dos directorios. Recuerda
que `dd` actúa sobre lo marcado. `<esc>` quita las marcas.

## Qué se compara

- Se lee el contenido, no solo el tamaño y la fecha. Con mucho que leer, tarda.
- De los enlaces se compara a dónde apuntan.
- Un directorio que solo está en un lado sale una vez, sin lo que contiene.
- Los ocultos cuentan si se ven en el panel activo.
- No se entra en los archivos comprimidos.
- Se llega a 10 000 diferencias. Si hay más, el título dice «recortada».
