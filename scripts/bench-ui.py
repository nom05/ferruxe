#!/usr/bin/env python3
"""Mide R-04 (abrir 100 000 entradas), R-05 (teclas durante una copia),
R-06 (arranque) y V-24 (lista de 10 000 rutas) en un pseudoterminal.

Uso: scripts/bench-ui.py [--confine] [--claude] [--state] [--window] [--tmp] [ejecutable]
Con --confine, todo se mide con `confine` en el directorio temporal, salvo la copia
de 2 GB: su origen está en /dev/shm y el límite que tiene dentro los dos es `/` (T-14).
Con --claude, además, un cliente conectado pide `state` cada 100 ms (K-20), y se mide
cuánto tarda en contestar. R-06 no cambia: al arrancar no hay nadie conectado.
Con --state, solo se mide eso último, en unos segundos.
Con --window, el recuadro de Claude está a la vista, con un programa de mentira que
escribe sin parar, y se mide también cuánto tarda en llegarle una tecla (K-41). La V-24
no se repite.
Con --tmp, todo va en /tmp, también lo que se copia, y `confine` no sale de ahí.
Si no, trabaja en un directorio temporal dentro de target/, que borra al acabar. Para
R-05 usa además otro en /dev/shm, con 2 GB.
"""
import fcntl
import json
import os
import pty
import select
import shutil
import signal
import socket
import statistics
import struct
import sys
import tempfile
import termios
import threading
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FIRST = b"!!primera"
CONFINE = "--confine" in sys.argv
STATE = "--state" in sys.argv
CLAUDE = STATE or "--claude" in sys.argv
WINDOW = "--window" in sys.argv
TMP = "--tmp" in sys.argv
ARGS = [a for a in sys.argv[1:] if not a.startswith("--")]
ANSWERS = []

# Hace de Claude Code: un proceso llena la pantalla de colores sin parar, si existe
# `$HOME/llenar`, y el otro apunta cuándo le llega cada tecla. El reloj es el mismo que
# el de este programa: CLOCK_MONOTONIC.
FAKE = """#!/usr/bin/env python3
import os, time, tty
tty.setraw(0)
if os.path.exists(os.environ["HOME"] + "/llenar") and os.fork() == 0:
    n = 0
    while True:
        rows = (f"\\x1b[{r};1H\\x1b[38;5;{(n + r) % 256}m" + f"{n + r:08} " * 7 for r in range(1, 20))
        os.write(1, "".join(rows).encode())
        n += 1
os.write(1, b"LISTO")
with open(os.environ["HOME"] + "/llegadas", "w", buffering=1) as out:
    while key := os.read(0, 1):
        print(time.perf_counter(), key.hex(), file=out)
"""


def configure(home, base, text=""):
    os.makedirs(f"{home}/.config/ferruxe", exist_ok=True)
    limit = f'[behavior]\nconfine = "{base}"\n' if CONFINE else ""
    with open(f"{home}/.config/ferruxe/config.toml", "w") as f:
        f.write(limit + text)
        if WINDOW:
            # Con dos paneles no hay vista previa que enseñe la lista antes de tiempo.
            f.write('[ui]\nview = "dual"\n[claude]\nwindow = "panel"\n')
    if WINDOW:
        os.makedirs(f"{home}/bin", exist_ok=True)
        with open(f"{home}/bin/claude", "w") as f:
            f.write(FAKE)
        os.chmod(f"{home}/bin/claude", 0o755)
        open(f"{home}/llenar", "w").close()
    if CLAUDE or WINDOW:
        # Ya ha dicho que sí.
        os.makedirs(f"{home}/.local/state/ferruxe", exist_ok=True)
        with open(f"{home}/.local/state/ferruxe/state.toml", "w") as f:
            f.write("claude = true\n")
        os.makedirs(f"{home}/run", mode=0o700, exist_ok=True)


class Client:
    """Pide `state` cada 100 ms desde otro hilo, hasta que se cierra."""

    def __init__(self, path, every=0.1):
        self.socket = socket.socket(socket.AF_UNIX)
        self.socket.connect(path)
        self.lines = self.socket.makefile("rb")
        version = json.loads(self.lines.readline())["ferruxe"]
        self.write({"version": version})
        assert json.loads(self.lines.readline()) == {"welcome": True}
        self.times, self.last, self.every = [], None, every
        self.ended = threading.Event()
        self.thread = threading.Thread(target=self.ask, daemon=True)
        self.thread.start()

    def write(self, value):
        self.socket.sendall(json.dumps(value).encode() + b"\n")

    def ask(self):
        n = 0
        while not self.ended.wait(self.every):
            n += 1
            start = time.perf_counter()
            try:
                self.write({"id": n, "tool": "state", "args": {}})
                line = self.lines.readline()
            except OSError:
                return
            if not line:
                return
            self.times.append(time.perf_counter() - start)
            self.last = line

    def close(self):
        self.ended.set()
        self.thread.join(5)
        self.socket.close()
        ANSWERS.extend(self.times)


class Program:
    def __init__(self, exe, args, cwd, home):
        env = {
            "HOME": home,
            "PATH": f"{home}/bin:/usr/bin:/bin",
            "TERM": "xterm-256color",
            "COLORTERM": "truecolor",
            "XDG_RUNTIME_DIR": f"{home}/run",
        }
        self.home, self.client, self.window = home, None, False
        self.start = time.perf_counter()
        self.pid, self.fd = pty.fork()
        if self.pid == 0:
            os.chdir(cwd)
            # Estrecha: sin preview que enseñe la lista antes de tiempo.
            width = 160 if WINDOW else 60
            fcntl.ioctl(0, termios.TIOCSWINSZ, struct.pack("HHHH", 45, width, 0, 0))
            os.execve(exe, [exe, *args], env)
        self.seen = b""

    def until(self, text, limit=20.0):
        """Segundos desde self.start hasta que aparece el texto."""
        end = time.perf_counter() + limit
        while text not in self.seen:
            if not select.select([self.fd], [], [], max(0, end - time.perf_counter()))[0]:
                raise SystemExit(f"no aparece {text!r}: {self.seen[-300:]!r}")
            self.seen += os.read(self.fd, 65536)
        return time.perf_counter() - self.start

    def send(self, keys):
        self.quiet()
        self.seen = b""
        self.start = time.perf_counter()
        os.write(self.fd, keys)

    def quiet(self):
        if self.window:
            # No calla nunca: se lee lo que haya durante un momento.
            end = time.perf_counter() + 0.03
            while time.perf_counter() < end:
                if select.select([self.fd], [], [], 0.005)[0]:
                    self.seen += os.read(self.fd, 65536)
            return
        end = time.perf_counter() + 5
        while select.select([self.fd], [], [], 0.03)[0]:
            self.seen += os.read(self.fd, 65536)
            if time.perf_counter() > end:
                raise SystemExit("ferruxe no para de dibujar")

    def connect(self, every=0.1):
        """Con --claude, deja un cliente preguntando; con --window, abre el recuadro."""
        if WINDOW:
            self.open_window()
            self.send(b"\x17h")
            self.until(b"NORMAL")
        if not CLAUDE:
            return
        self.send(b":claude on\r")
        path = f"{self.home}/run/ferruxe/{self.pid}.sock"
        end = time.perf_counter() + 5
        while not os.path.exists(path):
            if time.perf_counter() > end:
                raise SystemExit("ferruxe no escucha")
            self.quiet()
        self.client = Client(path, every)
        self.quiet()

    def open_window(self):
        arrived = f"{self.home}/llegadas"
        if os.path.exists(arrived):
            os.remove(arrived)
        # El segundo acepta el modelo que propone.
        self.send(b":claude\r\r")
        self.until(b"CLAUDE")
        end = time.perf_counter() + 5
        while not os.path.exists(arrived):
            if time.perf_counter() > end:
                raise SystemExit("el programa del recuadro no arranca")
            time.sleep(0.01)
        self.window = True
        self.quiet()

    def close(self):
        if self.client:
            self.client.close()
        os.kill(self.pid, signal.SIGKILL)
        os.waitpid(self.pid, 0)
        os.close(self.fd)


def report(name, times):
    ms = sorted(t * 1000 for t in times)
    p99 = ms[min(len(ms) - 1, int(len(ms) * 0.99))]
    print(
        f"{name:<52} mediana {statistics.median(ms):7.2f} ms   "
        f"p99 {p99:7.2f} ms   máx {ms[-1]:7.2f} ms   n={len(ms)}",
        flush=True,
    )


def main():
    exe = os.path.abspath(ARGS[0] if ARGS else f"{ROOT}/target/release/ferruxe")
    os.makedirs(f"{ROOT}/target", exist_ok=True)
    base = tempfile.mkdtemp(prefix="bench-ui-", dir="/tmp" if TMP else f"{ROOT}/target")
    try:
        home, small, big = f"{base}/home", f"{base}/small", f"{base}/up/big"
        for d in (home, small, big):
            os.makedirs(d)
        configure(home, base)
        if STATE:
            big_state(exe, base, home)
            return
        if WINDOW:
            typed(exe, base, home)
        for name in ("!!primera", "b", "c"):
            open(f"{small}/{name}", "w").close()
        open(f"{big}/{FIRST.decode()}", "w").close()
        for i in range(99_999):
            os.close(os.open(f"{big}/fichero-{i}.txt", os.O_CREAT | os.O_WRONLY))

        frame, listed = [], []
        for _ in range(40):
            p = Program(exe, ["."], small, home)
            frame.append(p.until(b"NORMAL"))
            listed.append(p.until(FIRST))
            p.close()
        report("R-06 arranque, primer fotograma", frame)
        report("R-06 arranque, lista visible", listed)

        opened = []
        for _ in range(15):
            p = Program(exe, ["."], f"{base}/up", home)
            p.until(b"big")
            p.connect()
            p.send(b"l")
            opened.append(p.until(FIRST))
            p.close()
        report("R-04 abrir 100 000 entradas", opened)

        p = Program(exe, ["."], big, home)
        p.until(FIRST)
        p.connect()
        keys = []
        for i in range(200):
            p.send(b"j" if i % 2 == 0 else b"k")
            keys.append(p.until(b"fichero-0.txt" if i % 2 == 0 else FIRST) if WINDOW else first(p))
        p.close()
        report("Tecla j/k con 100 000 entradas", keys)
        shutil.rmtree(big)
        if not WINDOW:
            long_list(exe, base)
        during_copies(exe, base, home)
        if CLAUDE:
            report("state, en todo lo anterior", ANSWERS)
            big_state(exe, base, home)
    finally:
        shutil.rmtree(base)


def typed(exe, base, home):
    """K-41: desde que se pulsa una tecla hasta que la lee el programa del recuadro."""
    for floods in (True, False):
        if not floods:
            os.remove(f"{home}/llenar")
        p = Program(exe, ["."], base, home)
        p.until(b"NORMAL")
        p.open_window()
        sent = []
        for i in range(500):
            p.quiet()
            sent.append(time.perf_counter())
            os.write(p.fd, b"%c" % (97 + i % 26))
        end = time.perf_counter() + 5
        lines = []
        while len(lines) < len(sent) and time.perf_counter() < end:
            p.quiet()
            with open(f"{home}/llegadas") as f:
                lines = f.read().splitlines()
        p.close()
        assert [bytes.fromhex(l.split()[1]) for l in lines] == [b"%c" % (97 + i % 26) for i in range(500)]
        times = [float(l.split()[0]) - s for l, s in zip(lines, sent)]
        what = "que no para" if floods else "en silencio"
        report(f"K-41 tecla hasta el programa {what}", times)
    open(f"{home}/llenar", "w").close()


def big_state(exe, base, home):
    """K-20: 10 000 entradas y 200 marcados."""
    top = f"{base}/muchos"
    os.makedirs(top)
    open(f"{top}/{FIRST.decode()}", "w").close()
    for i in range(9_999):
        name = "marcado" if i < 200 else "fichero"
        open(f"{top}/{name}-{i}.txt", "w").close()
    p = Program(exe, ["."], top, home)
    p.until(FIRST)
    p.connect(every=0.005)
    # Lo último: otra orden quitaría las marcas.
    p.send(b":select marcado*\r")
    time.sleep(3)
    client = p.client
    p.close()
    state = json.loads(client.last)["ok"]
    pane = state["panes"][0]
    assert (pane["entries"], pane["marked"]["count"]) == (10_000, 200), pane["marked"]["count"]
    # Las del principio son de antes de marcar.
    report("K-20 state, 10 000 entradas y 200 marcados", client.times[100:])
    shutil.rmtree(top)


def long_list(exe, base):
    """V-24: 10 000 ficheros de 1000 directorios, que escribe una orden."""
    home, top = f"{base}/home-lista", f"{base}/lista"
    configure(home, base, f'[commands]\nlista = "!cat {base}/rutas %u"\n')
    # La primera no se ve hasta que la lista está abierta.
    paths = [f"d{i % 1000}/fichero-{i}.txt" for i in range(9_999)]
    paths.insert(0, f"d0/{FIRST.decode()}")
    for i in range(1000):
        os.makedirs(f"{top}/d{i}")
    for path in paths:
        open(f"{top}/{path}", "w").close()
    with open(f"{base}/rutas", "w") as f:
        f.write("\n".join(paths) + "\n")
    opened, keys = [], []
    for n in range(15):
        p = Program(exe, ["."], top, home)
        p.until(b"d0")
        p.send(b":lista")
        p.send(b"\r")
        opened.append(p.until(FIRST))
        if n == 0:
            p.until(b"10000 ")
            p.connect()
            for i in range(200):
                p.send(b"j" if i % 2 == 0 else b"k")
                keys.append(first(p))
        p.close()
    report("V-24 abrir una lista de 10 000 rutas", opened)
    report("V-24 tecla j/k en esa lista", keys)
    shutil.rmtree(top)


def during_copies(exe, base, home):
    """R-05: el destino está en el disco; el origen, en el disco o en memoria."""
    small = f"{base}/copia-1/a/arbol"
    # En memoria, 50 000 se copian antes de poder medir nada.
    count = 200_000 if TMP else 50_000
    for i in range(count):
        if i % 500 == 0:
            os.makedirs(f"{small}/d{i // 500}")
        with open(f"{small}/d{i // 500}/f{i}", "wb") as f:
            f.write(b"x" * 4096)
    rounds = [t for _ in range(4) for t in keys_while(exe, home, small)]
    report(f"R-05 tecla mientras se copian {count // 1000} 000 de 4 KB", rounds)
    shutil.rmtree(f"{base}/copia-1")
    memory = tempfile.mkdtemp(prefix="ferruxe-bench-", dir=base if TMP else "/dev/shm")
    if CONFINE and not TMP:
        configure(home, "/")
    try:
        with open(f"{memory}/grande", "wb") as f:
            block = os.urandom(1 << 20)
            for _ in range(2048):
                f.write(block)
        # Un enlace al directorio: `yy` toma el fichero a través de él.
        os.makedirs(f"{base}/copia-2")
        os.symlink(memory, f"{base}/copia-2/a")
        big = f"{base}/copia-2/a/grande"
        rounds = [t for _ in range(4) for t in keys_while(exe, home, big)]
        report("R-05 tecla mientras se copian 2 GB", rounds)
    finally:
        shutil.rmtree(memory)


def keys_while(exe, home, source):
    """Copia `source`, que está en `a`, a su vecino `b`, y mueve allí el cursor."""
    top = os.path.dirname(os.path.dirname(source))
    target = f"{top}/b"
    os.makedirs(target)
    names = (b"PRIMERO-DE-DOS", b"SEGUNDO-DE-DOS")
    for name in names:
        open(f"{target}/{name.decode()}", "w").close()
    done = f"{target}/{os.path.basename(source)}"
    # Con la ruta del enlace, para que `h` vuelva a `top`.
    p = Program(exe, [f"{top}/a"], home, home)
    p.until(os.path.basename(source).encode())
    p.connect()
    p.send(b"yyhjl")
    p.until(names[1])
    p.send(b"p")
    # Lo que se escribe justo tras `p` espera a su resultado hasta 250 ms, a
    # propósito. Lo que se mide es la copia ya en marcha.
    time.sleep(0.25)
    deadline = time.perf_counter() + 20
    times = []
    down = True
    while not os.path.exists(done) and time.perf_counter() < deadline:
        # Sin esperar a que calle: el panel se redibuja mientras tanto.
        while select.select([p.fd], [], [], 0)[0]:
            os.read(p.fd, 65536)
        p.seen = b""
        p.start = time.perf_counter()
        os.write(p.fd, b"j" if down else b"k")
        # Solo el movimiento del cursor vuelve a escribir los nombres.
        text = names[1] if down else names[0]
        while text not in p.seen and not os.path.exists(done):
            if select.select([p.fd], [], [], 0.05)[0]:
                p.seen += os.read(p.fd, 65536)
            elif time.perf_counter() > deadline:
                raise SystemExit("una tecla no ha tenido respuesta")
        if text not in p.seen:
            break  # la copia ha acabado antes y la lista es otra
        times.append(time.perf_counter() - p.start)
        down = not down
        time.sleep(0.003)
    p.close()
    shutil.rmtree(target)
    return times


def first(p):
    """Segundos hasta el primer byte de respuesta."""
    select.select([p.fd], [], [], 5)
    return time.perf_counter() - p.start


main()
