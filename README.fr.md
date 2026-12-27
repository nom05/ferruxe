# ferruxe

[English](README.md) · [Español](README.es.md) · Français · [Galego](README.gl.md)

Un gestionnaire de fichiers pour le terminal avec la grammaire de
[vifm](https://vifm.info) : compteurs, opérateurs, mouvements et registres, comme dans
Vim. Il copie vite sans mettre vos fichiers en danger, et presque tout s'annule.

![ferruxe avec un répertoire, son parent et l'aperçu d'un fichier](docs/images/miller-fr.svg)

- **Grammaire de Vim :** `3dd`, `d4j`, `"ayy`, `V`, `.`, et une fenêtre avec la suite possible.
- **Copies prudentes :** aucun fichier à moitié écrit, une file avec progression, et `u` pour annuler.
- **Corbeille** partagée avec le bureau, sur tous les disques.
- **Recherche floue** intégrée, et aperçu avec couleurs et images.
- **Archives comme des dossiers**, renommage en masse dans votre éditeur et comparaison de répertoires.
- **Claude à côté,** si vous le demandez : il cherche des fichiers et les montre en liste. Il
  ne fait que regarder et indiquer.
- **S'entend avec tuios, zellij et tmux :** l'éditeur s'ouvre à côté, et avec `:multiplexer`
  ferruxe reste ouvert si la connexion est coupée.
- **Importe votre `vifmrc`** sans l'exécuter.
- En français, anglais, espagnol et galicien.

## Installation

Il faut Linux. Téléchargez le [binaire](https://github.com/nom05/ferruxe/releases)
pour x86_64 ou ARM64, ou compilez-le avec [Rust](https://rustup.rs) 1.97 ou plus récent :

```sh
cargo install --git https://github.com/nom05/ferruxe --locked
```

Les icônes demandent une police [Nerd Font](https://www.nerdfonts.com). Sans elle,
mettez ceci dans `~/.config/ferruxe/config.toml` :

```toml
[ui]
icons = "ascii"
```

## Premiers pas

| Touches | Action |
| --- | --- |
| `j` `k` `h` `l` | Se déplacer, remonter, entrer ou ouvrir |
| `yy` `dd` `p` | Copier, couper, coller |
| `V` `t` | Sélectionner plusieurs fichiers, en marquer un |
| `u` | Annuler |
| `/` | Chercher dans toute l'arborescence |
| `<tab>` `M` | Changer de panneau, vue à deux panneaux |
| `:help` | Liste des commandes |
| `ZZ` | Quitter |

Si vous venez de vifm, `ferruxe import-vifmrc` traduit votre configuration.

## La fonction `fe`

Elle ouvre ferruxe et, à la sortie, laisse le shell dans le dernier répertoire. Pour
bash et zsh ; celle de fish est dans le [manuel](docs/manual/en/install.md#the-fe-function).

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

## Documentation

- [Manuel en anglais](docs/manual/en/README.md)
- [Manuel en espagnol](docs/manual/es/README.md)

**La traduction française n'a pas encore été relue par une personne francophone.** Les
corrections de [`locales/fr.ftl`](locales/fr.ftl) et de cette page sont bienvenues.

## Licence

[MIT](LICENSE).
