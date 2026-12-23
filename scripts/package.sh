#!/bin/sh
# Compila el binario estático y lo empaqueta con sus licencias y el manual.
#
# Uso: scripts/package.sh x86_64-unknown-linux-musl
# Deja target/dist/ferruxe-VERSIÓN-DESTINO.tar.gz. El destino tiene que ser de la
# misma arquitectura que esta máquina: el binario se ejecuta para comprobarlo.
set -eu

target=${1:?falta el destino, por ejemplo x86_64-unknown-linux-musl}
cd "$(dirname "$0")/.."
build=${CARGO_TARGET_DIR:-target}
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
name=ferruxe-$version-$target
dist=target/dist

cargo build --release --locked --target "$target"
exe=$build/$target/release/ferruxe

# Sin intérprete no hay bibliotecas dinámicas que buscar.
if readelf -lW "$exe" | grep -q INTERP; then
    echo "$exe no es estático" >&2
    exit 1
fi
case $("$exe" --version) in
    *"$version"*) ;;
    *) echo "$exe no dice la versión $version" >&2; exit 1 ;;
esac

rm -rf "${dist:?}/$name"
mkdir -p "$dist/$name/docs"
cargo run --quiet --locked --example notices -- --target "$target" \
    > "$dist/$name/THIRD-PARTY.txt"
cp "$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html" \
    "$dist/$name/RUST-LIBRARY.html"
cp "$exe" LICENSE README*.md "$dist/$name/"
cp -r docs/manual docs/images "$dist/$name/docs/"
strip "$dist/$name/ferruxe"
tar -C "$dist" --sort=name --owner=0 --group=0 --numeric-owner \
    -czf "$dist/$name.tar.gz" "$name"
echo "$dist/$name.tar.gz"
