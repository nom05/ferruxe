#!/usr/bin/env bash
# Abre ferruxe en una carpeta de prueba de /tmp, con su propio HOME: ni tu
# configuración, ni tu sesión, ni tu papelera.
#
# Uso: scripts/sandbox.sh [--release] [--claude] [argumentos de ferruxe]
# Sin argumentos abre `uno` y `dos`, y ferruxe no sale de la carpeta de prueba:
# la pone como límite con `confine`. Las órdenes de shell sí pueden salir. Con
# argumentos no hay límite, y fuera de esa carpeta los ficheros son los de verdad.
#
# Con --claude, para probar `:claude` con tu sesión de Claude Code, se queda tu
# HOME: sin él, Claude Code pediría iniciar sesión. La configuración, la sesión y
# la papelera de ferruxe siguen en la carpeta de prueba, y el límite se pone
# siempre, también con argumentos.
#
# Al salir pregunta si borra la carpeta. Si con `:multiplexer` te has soltado y
# ferruxe sigue abierto en ella, no lo pregunta: te dice cómo volver.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
profile=debug
build=()
claude=
while true; do
    case ${1:-} in
    --release)
        profile=release
        build=(--release)
        ;;
    --claude) claude=yes ;;
    *) break ;;
    esac
    shift
done
cargo build --manifest-path "$root/Cargo.toml" --target-dir "$root/target" "${build[@]}"

box=$(mktemp -d /tmp/ferruxe-prueba.XXXXXX)
mkdir -p "$box"/uno/{a,b,c/sub} "$box"/dos/a "$box"/.config/ferruxe

# El mismo nombre en varias carpetas, y uno distinto en cada una.
for dir in a b c; do
    echo "$dir" >"$box/uno/$dir/x.log"
    echo "$dir" >"$box/uno/$dir/$dir.log"
done
echo dentro >"$box/uno/c/sub/hondo.log"
# Para :compare: uno igual, uno distinto y uno que solo está en `dos`.
cp -p "$box/uno/a/x.log" "$box/dos/a/x.log"
echo otro >"$box/dos/a/a.log"
echo solo >"$box/dos/solo-en-dos.txt"
# Nombres difíciles, un oculto, un enlace, un ejecutable y un comprimido.
echo espacios >"$box/uno/con espacios y 'comillas'.txt"
echo guion >"$box/uno/-guion.txt"
echo bytes >"$box/uno/"$'no-utf8-\xff.txt'
echo oculto >"$box/uno/.oculto"
ln -s a "$box/uno/enlace"
printf '#!/bin/sh\necho hola\n' >"$box/uno/hola.sh"
chmod +x "$box/uno/hola.sh"
tar -czf "$box/uno/logs.tar.gz" -C "$box/uno" a b

# La ruta absoluta y sin enlaces, que es la que pide `confine`.
limit=
if (($# == 0)) || [[ $claude ]]; then
    limit="confine = \"$(readlink -f "$box")\""
fi
cat >"$box/.config/ferruxe/config.toml" <<TOML
[behavior]
shell = true
$limit

[commands]
logs = "!find . -name '*.log' %u"
TOML

cat <<TEXT
Carpeta de prueba: $box${limit:+ (ferruxe no sale de ella)}
  :logs     lista con todos los .log
  :!orden   activada, para cambiar cosas «desde fuera»: :!mv a/a.log a/z.log
TEXT
if [[ $claude ]]; then
    echo "  :claude   Claude Code con tu sesión; también :claude curso"
fi

if (($# == 0)); then
    set -- "$box/uno" "$box/dos"
fi
status=0
(
    # `exec` lo conserva, y la sesión de `:multiplexer` lleva este número.
    echo "$BASHPID" >"$box/.pid"
    cd "$box"
    ferruxe="$root/target/$profile/ferruxe"
    if [[ $claude ]]; then
        # Claude Code se instala y se actualiza en XDG_DATA_HOME: con la de la
        # prueba, borrar la carpeta podría dejarte sin él. Recibe las tuyas.
        if real=$(type -P claude); then
            mkdir "$box/bin"
            {
                echo '#!/usr/bin/env bash'
                for name in XDG_STATE_HOME XDG_DATA_HOME PATH; do
                    if [[ ${!name+x} ]]; then
                        printf 'export %s=%q\n' "$name" "${!name}"
                    else
                        echo "unset $name"
                    fi
                done
                printf 'exec %q "$@"\n' "$(realpath -s "$real")"
            } >"$box/bin/claude"
            chmod +x "$box/bin/claude"
            export PATH="$box/bin:$PATH"
        fi
        export XDG_STATE_HOME="$box/.local/state" XDG_DATA_HOME="$box/.local/share"
        exec "$ferruxe" --config "$box/.config/ferruxe/config.toml" "$@"
    fi
    unset XDG_CONFIG_HOME XDG_STATE_HOME XDG_DATA_HOME XDG_CACHE_HOME
    HOME=$box exec "$ferruxe" "$@"
) || status=$?

session=ferruxe-$(<"$box/.pid")

# zellij con el HOME y la caché que tenía ferruxe: ahí apunta los nombres.
zellij_there() (
    if [[ ! $claude ]]; then
        export HOME=$box
        unset XDG_CACHE_HOME
    fi
    zellij "$@"
)

# El multiplexor en el que sigue abierto, si lo está.
where_it_is() {
    # Con el nombre entero. No vale `-w`: tuios le pega los colores.
    local name="$session([^0-9]|\$)"
    if type -P tuios >/dev/null && grep -Eq -- "$name" <<<"$(tuios ls 2>/dev/null)"; then
        echo tuios
    elif type -P tmux >/dev/null && tmux has-session -t "=$session" 2>/dev/null; then
        echo tmux
    elif type -P zellij >/dev/null &&
        grep -v EXITED <<<"$(zellij_there ls -n 2>/dev/null)" | grep -E -- "$name" >/dev/null; then
        echo zellij
    fi
}

one=$(where_it_is)
if [[ $one ]]; then
    # tuios cierra la suya un momento después de salir de ferruxe.
    sleep 0.5
    one=$(where_it_is)
fi
if [[ $one ]]; then
    case $one in
    tuios) back="tuios attach $session --terminal-mode" ;;
    tmux) back="tmux attach -t $session" ;;
    # Con tu HOME solo se vería un código.
    zellij)
        back="zellij attach $session"
        if [[ ! $claude ]]; then
            back="HOME=$box ${XDG_CACHE_HOME:+XDG_CACHE_HOME= }$back"
        fi
        ;;
    esac
    cat <<TEXT

ferruxe sigue abierto en $box. Desde esta terminal se vuelve con:
  $back
Cuando salgas de él, puedes borrar la carpeta:
  rm -rf -- $box
TEXT
    exit "$status"
fi

# Se pregunta: ahí, o en su papelera, puede haber algo que hayas traído de fuera.
answer=
read -r -p "¿Borrar $box, con su papelera? [s/N] " answer || true
if [[ $answer == [sS] ]]; then
    rm -rf -- "$box"
else
    echo "Se queda en $box"
fi
exit "$status"
