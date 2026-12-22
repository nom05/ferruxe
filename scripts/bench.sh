#!/usr/bin/env bash
# Mide R-01, R-02 y R-03 contra cp y vifm.
#
# Uso: scripts/bench.sh [r01] [r02] [r03] [vifm] [threads]
#   (sin nada, los cuatro primeros)
#   SIZE_GB=4   tamaño del fichero de R-01 (la meta habla de 10)
#   RUNS=5      repeticiones
#   COLD=1      saca el origen de la caché antes de cada copia, sin privilegios
#
# Trabaja en un directorio temporal dentro de target/, que borra al acabar.
# Todos los tiempos incluyen un «sync -f» del destino: la misma
# sincronización para todos.
set -euo pipefail
export LC_ALL=C

root=$(cd "$(dirname "$0")/.." && pwd)
SIZE_GB=${SIZE_GB:-4}
RUNS=${RUNS:-5}
COLD=${COLD:-0}
cd "$root"
cargo build --release --quiet --example copy
engine=$root/target/release/examples/copy
base=$(mktemp -d "$root/target/bench-XXXXXX")
trap 'rm -rf "$base"' EXIT
mkdir "$base/src" "$base/trash"

forget() { # saca de la caché lo que haya en el origen
    [ "$COLD" = 1 ] || return 0
    sync -f "$base"
    find "$1" -type f -print0 | python3 -c '
import os, sys
for path in sys.stdin.buffer.read().split(b"\0")[:-1]:
    fd = os.open(path, os.O_RDONLY)
    os.posix_fadvise(fd, 0, 0, os.POSIX_FADV_DONTNEED)
    os.close(fd)'
}

once() { # nombre origen orden...: copia a $out y apunta los segundos
    local name=$1 from=$2
    shift 2
    out=$base/out
    rm -rf "$out"
    mkdir "$out"
    sync -f "$base"
    forget "$from"
    local start copied end
    start=$(date +%s%N)
    "$@" >/dev/null
    copied=$(date +%s%N)
    sync -f "$out"
    end=$(date +%s%N)
    [ -e "$out/$(basename "$from")" ] || { echo "$name no ha copiado nada" >&2; exit 1; }
    echo "$name $(((copied - start) / 1000)) $(((end - start) / 1000))" >>"$base/times"
}

# rounds orden...: una pasada de calentamiento que no cuenta y las demás,
# cambiando cada vez quién va primero.
rounds() {
    local i
    for i in $(seq 0 "$RUNS"); do
        if [ $((i % 2)) = 0 ]; then "$1" && "$2"; else "$2" && "$1"; fi
        [ "$i" != 0 ] || rm "$base/times"
    done
}

report() {
    python3 - "$base/times" "$1" <<'PY'
import statistics, sys
times = {}
for line in open(sys.argv[1]):
    name, copied, total = line.split()
    times.setdefault(name, []).append((int(copied) / 1000, int(total) / 1000))
print(f"== {sys.argv[2]}")
first = None
for name, pairs in sorted(times.items()):
    copied, total = ([p[i] for p in pairs] for i in (0, 1))
    a, b = statistics.median(copied), statistics.median(total)
    first = first or (a, b)
    print(f"{name:<9} copia {a:8.1f} ms ({a / first[0]:4.2f}×)   con sync {b:8.1f} ms"
          f" ({b / first[1]:4.2f}×)  [{min(total):.0f}–{max(total):.0f}]  n={len(pairs)}", flush=True)
PY
    rm "$base/times"
}

ours() { "$engine" "$@" "$base/out" "$base/trash"; }

# vifm copia él mismo, sin llamar a cp, con una configuración propia y vacía.
vifm_copy() {
    mkdir -p "$base/vifm"
    HOME=$base/vifm VIFM=$base/vifm TERM=xterm script -qec "command vifm \
        -c 'set syscalls' -c '%copy $base/out' -c 'qa!' '$(dirname "$1")'" /dev/null </dev/null
}
has_vifm() { type -P vifm >/dev/null && command -v script >/dev/null; }

r01() {
    local file=$base/src/grande
    head -c "${SIZE_GB}G" /dev/urandom >"$file"
    a() { once cp "$file" cp --reflink=never "$file" "$base/out"; }
    b() { once ferruxe "$file" ours --no-clone --no-range "$file"; }
    rounds a b
    report "R-01 un fichero de $SIZE_GB GB copiando los datos (sin reflink), frío=$COLD"
    rm "$file"
}

vifm() { # aparte y con 1 GB, porque sincroniza cada poco y tarda mucho más
    has_vifm || { echo "vifm no está instalado"; return; }
    local file=$base/src/grande
    head -c 1G /dev/urandom >"$file"
    a() { once vifm "$file" vifm_copy "$file"; }
    b() { once ferruxe "$file" ours --no-clone --no-range "$file"; }
    rounds a b
    report "vifm, un fichero de 1 GB copiando los datos, frío=$COLD"
    rm "$file"
    file=$base/src/arbol
    small_files "$file" 5000 4096
    rounds a b
    report "vifm, 5000 ficheros de 4 KB, frío=$COLD"
    rm -rf "$file"
}

small_files() { # directorio, cuántos, tamaño
    python3 - "$@" <<'PY'
import os, sys
root, count, size = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
for i in range(count):
    if i % 500 == 0:
        os.makedirs(f"{root}/d{i // 500}")
    with open(f"{root}/d{i // 500}/f{i}", "wb") as f:
        f.write(os.urandom(size))
PY
}

r02() {
    local tree=$base/src/arbol
    small_files "$tree" 50000 4096
    a() { once cp-r "$tree" cp -r "$tree" "$base/out"; }
    b() { once ferruxe "$tree" ours "$tree"; }
    rounds a b
    report "R-02 50 000 ficheros de 4 KB, frío=$COLD"
    a() { once cp-r "$tree" cp -r --reflink=never "$tree" "$base/out"; }
    b() { once ferruxe "$tree" ours --no-clone --no-range "$tree"; }
    rounds a b
    report "R-02 lo mismo, copiando los datos (sin reflink), frío=$COLD"
    rm -rf "$tree"
}

r03() {
    local file=$base/src/enorme
    # 40 GB que ocupan 1: el mismo contenido enlazado muchas veces.
    head -c 1G /dev/urandom >"$base/src/pieza"
    python3 - "$base/src/pieza" "$file" <<'PY'
import fcntl, os, struct, sys
piece, out = os.open(sys.argv[1], os.O_RDONLY), os.open(sys.argv[2], os.O_CREAT | os.O_WRONLY)
os.fsync(os.open(sys.argv[1], os.O_WRONLY))
FICLONERANGE = 0x4020940D
for i in range(40):
    fcntl.ioctl(out, FICLONERANGE, struct.pack("qQQQ", piece, 0, 1 << 30, i << 30))
os.fsync(out)
PY
    a() { once cp "$file" cp "$file" "$base/out"; }
    b() { once ferruxe "$file" ours "$file"; }
    rounds a b
    report "R-03 un fichero de 40 GB en el mismo volumen btrfs"
}

threads() { # para elegir los hilos
    local tree=$base/src/arbol n
    small_files "$tree" "${COUNT:-20000}" "${BYTES:-4096}"
    for _ in $(seq "$RUNS"); do
        for n in 01 02 04 08 16; do
            once "hilos-$n" "$tree" ours ${FLAGS:-} --threads "$((10#$n))" "$tree"
        done
    done
    report "${COUNT:-20000} ficheros de ${BYTES:-4096} bytes según los hilos ${FLAGS:-}"
    rm -rf "$tree"
}

[ $# -gt 0 ] || set -- r01 r02 r03 vifm
for what; do "$what"; done
