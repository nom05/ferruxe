# ferruxe

[English](README.md) · [Español](README.es.md) · [Français](README.fr.md) · Galego

Un xestor de ficheiros para a terminal coa gramática de [vifm](https://vifm.info):
contadores, operadores, movementos e rexistros, como en Vim. Copia axiña sen arriscar
os teus ficheiros, e case todo se pode desfacer.

![ferruxe cun directorio, o de arriba e a vista previa dun ficheiro](docs/images/miller-gl.svg)

- **Gramática de Vim:** `3dd`, `d4j`, `"ayy`, `V`, `.`, e unha xanela co que pode seguir.
- **Copias coidadosas:** sen ficheiros a medias, con cola, progreso e `u` para desfacer.
- **Papeleira** compartida co escritorio, en todos os discos.
- **Buscador difuso** propio, e vista previa con cores e imaxes.
- **Arquivos comprimidos como cartafoles**, renomeado en bloque co teu editor e comparación de directorios.
- **Claude ao lado,** se o pides: busca ficheiros e amósachos como lista. Só mira e
  sinala.
- **Enténdese con tuios, zellij e tmux:** o editor ábrese ao lado, e con `:multiplexer`
  ferruxe segue vivo se se corta a conexión.
- **Importa o teu `vifmrc`** sen executalo.
- En galego, español, inglés e francés.

## Instalación

Precisas Linux. Descarga o [binario](https://github.com/nom05/ferruxe/releases)
para x86_64 ou ARM64, ou compílao con [Rust](https://rustup.rs) 1.97 ou posterior:

```sh
cargo install --git https://github.com/nom05/ferruxe --locked
```

As iconas precisan unha fonte [Nerd Font](https://www.nerdfonts.com). Sen ela, pon isto
en `~/.config/ferruxe/config.toml`:

```toml
[ui]
icons = "ascii"
```

## Primeiros pasos

| Teclas | Acción |
| --- | --- |
| `j` `k` `h` `l` | Moverse, subir de directorio, entrar ou abrir |
| `yy` `dd` `p` | Copiar, cortar, pegar |
| `V` `t` | Seleccionar varios, marcar un |
| `u` | Desfacer |
| `/` | Buscar en toda a árbore |
| `<tab>` `M` | Cambiar de panel, vista de dous paneis |
| `:help` | Lista de ordes |
| `ZZ` | Saír |

Se vés de vifm, `ferruxe import-vifmrc` traduce a túa configuración.

## A función `fe`

Abre ferruxe e, ao saír, deixa o shell no último directorio. Para bash e zsh; a de fish
está no [manual](docs/manual/es/install.md#la-función-fe).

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

A tradución ao francés está pendente de que a revise un falante nativo. Agradécense as
correccións a [`locales/fr.ftl`](locales/fr.ftl).

## Licenza

[MIT](LICENSE).
