# ferruxe

[English](README.md) · Español · [Français](README.fr.md) · [Galego](README.gl.md)

Un gestor de ficheros para la terminal con la gramática de
[vifm](https://vifm.info): contadores, operadores, movimientos y registros, como en
Vim. Copia deprisa sin arriesgar tus ficheros, y casi todo se puede deshacer.

![ferruxe con un directorio, el de arriba y la vista previa de un fichero](docs/images/miller-es.svg)

- **Gramática de Vim:** `3dd`, `d4j`, `"ayy`, `V`, `.`, y una ventana con lo que puede seguir.
- **Copias cuidadosas:** sin ficheros a medias, con cola, progreso y `u` para deshacer.
- **Papelera** compartida con el escritorio, en todos los discos.
- **Buscador difuso** propio, y vista previa con colores e imágenes.
- **Archivos comprimidos como carpetas**, renombrado en bloque con tu editor y comparación de directorios.
- **Claude al lado,** si lo pides: busca ficheros y te los enseña como lista. Solo mira y
  señala.
- **Se entiende con tuios, zellij y tmux:** el editor se abre al lado, y con `:multiplexer`
  ferruxe sigue vivo si se corta la conexión.
- **Importa tu `vifmrc`** sin ejecutarlo.
- En español, inglés, francés y galego.

## Instalación

Necesitas Linux. Descarga el [binario](https://github.com/nom05/ferruxe/releases)
para x86_64 o ARM64, o compílalo con [Rust](https://rustup.rs) 1.97 o posterior:

```sh
cargo install --git https://github.com/nom05/ferruxe --locked
```

Los iconos necesitan una fuente [Nerd Font](https://www.nerdfonts.com). Sin ella, pon
esto en `~/.config/ferruxe/config.toml`:

```toml
[ui]
icons = "ascii"
```

## Primeros pasos

| Teclas | Acción |
| --- | --- |
| `j` `k` `h` `l` | Moverse, subir de directorio, entrar o abrir |
| `yy` `dd` `p` | Copiar, cortar, pegar |
| `V` `t` | Seleccionar varios, marcar uno |
| `u` | Deshacer |
| `/` | Buscar en todo el árbol |
| `<tab>` `M` | Cambiar de panel, vista de dos paneles |
| `:help` | Lista de órdenes |
| `ZZ` | Salir |

Si vienes de vifm, `ferruxe import-vifmrc` traduce tu configuración.

## La función `fe`

Abre ferruxe y, al salir, deja el shell en el último directorio. Para bash y zsh; la de
fish está en el [manual](docs/manual/es/install.md#la-función-fe).

```sh
fe() {
    local file dir code
    file=$(mktemp) || return
    command ferruxe --cwd-file "$file" "$@"
    code=$?
    dir=$(cat "$file"; printf x)
    dir=${dir%x}
    command rm -f -- "$file"
    if [ -n "$dir" ] && [ "$dir" != "$PWD" ]; then
        cd -- "$dir" || return
    fi
    return "$code"
}
```

## Documentación

- [Manual en español](docs/manual/es/README.md)
- [Manual en inglés](docs/manual/en/README.md)

La traducción al francés está pendiente de que la revise un hablante nativo. Se
agradecen las correcciones a [`locales/fr.ftl`](locales/fr.ftl).

## Licencia

[MIT](LICENSE).
