#!/usr/bin/env bash
# Abre ferruxe en una carpeta de prueba de /tmp, con su propio HOME: ni tu
# configuración, ni tu sesión, ni tu papelera.
#
# Uso: scripts/sandbox.sh [--release] [argumentos de ferruxe]
# Sin argumentos abre `uno` y `dos`, y ferruxe no sale de la carpeta de prueba:
# la pone como límite con `confine`. Las órdenes de shell sí pueden salir. Con
# argumentos no hay límite, y fuera de esa carpeta los ficheros son los de verdad.
# Al salir pregunta si borra la carpeta.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
profile=debug
build=()
if [[ ${1:-} == --release ]]; then
    profile=release
    build=(--release)
    shift
fi
cargo build --quiet --manifest-path "$root/Cargo.toml" --target-dir "$root/target" "${build[@]}"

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
if (($# == 0)); then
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

if (($# == 0)); then
    set -- "$box/uno" "$box/dos"
fi
status=0
(
    cd "$box"
    unset XDG_CONFIG_HOME XDG_STATE_HOME XDG_DATA_HOME XDG_CACHE_HOME
    HOME=$box exec "$root/target/$profile/ferruxe" "$@"
) || status=$?

# Se pregunta: ahí, o en su papelera, puede haber algo que hayas traído de fuera.
answer=
read -r -p "¿Borrar $box, con su papelera? [s/N] " answer || true
if [[ $answer == [sS] ]]; then
    rm -rf -- "$box"
else
    echo "Se queda en $box"
fi
exit "$status"
