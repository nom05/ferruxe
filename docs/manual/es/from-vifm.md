# Venir de vifm

## Traducir el vifmrc

```sh
ferruxe import-vifmrc            # enseña el resultado y un informe
ferruxe import-vifmrc --write    # lo guarda
```

Lee `~/.config/vifm/vifmrc`, o la ruta que le des, y **no ejecuta nada de él**. Con
`--write`, si ya tienes un `config.toml`, pregunta antes de sustituirlo.

## Qué se traduce

- Las opciones que tienen equivalente.
- `mark`, `command`, `nnoremap` y `vnoremap`.
- `filetype`, `filextype` y `fileviewer`.
- `set classify`, como iconos.

Un atajo que ya hace lo mismo en ferruxe no se repite.

## Léete el informe

Dice, con su número de línea, lo que no se ha traducido y por qué. Mira sobre todo
los `fileviewer`: si tenías uno para imágenes o para todos los ficheros, tapa la
vista previa de ferruxe. Bórralo del `config.toml` si prefieres la propia.

De los `if` solo se evalúa lo que se puede saber sin ejecutar nada. Lo demás va al
informe.

## Diferencias

| En ferruxe | En vifm |
| --- | --- |
| `/` es el buscador difuso; `:search` busca en la lista | `/` busca en la lista |
| `<c-u>` intercambia los paneles | Sube media página |
| `:!`, `s`, `,t` y `,T` vienen desactivados: [`shell = true`](command-line.md#órdenes-de-shell) | Activos |
| `:!` usa siempre `/bin/sh` | Usa tu shell |
| Las macros no necesitan comillas, y algunas se rechazan | Las pega en la orden |
| `<cr>` entra en los archivos comprimidos | Depende de tus reglas |
| `%m` enseña una ventana | Un menú |
| Se puede volver a una [lista](lists.md) (`%u`) con `<c-o>` | Se pierde al salir de ella |
| No hay `:mount`, complementos ni `vifmrc` | Sí |
