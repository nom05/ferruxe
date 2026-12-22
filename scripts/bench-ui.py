#!/usr/bin/env python3
"""Mide R-04 (abrir 100 000 entradas) y R-06 (arranque) en un pseudoterminal.

Uso: scripts/bench-ui.py [ejecutable]
Trabaja en un directorio temporal dentro de target/, que borra al acabar.
"""
import fcntl
import os
import pty
import select
import shutil
import signal
import statistics
import struct
import sys
import tempfile
import termios
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FIRST = b"!!primera"


class Program:
    def __init__(self, exe, args, cwd, home):
        env = {
            "HOME": home,
            "PATH": "/usr/bin:/bin",
            "TERM": "xterm-256color",
            "COLORTERM": "truecolor",
        }
        self.start = time.perf_counter()
        self.pid, self.fd = pty.fork()
        if self.pid == 0:
            os.chdir(cwd)
            # Estrecha: sin preview que enseñe la lista antes de tiempo.
            fcntl.ioctl(0, termios.TIOCSWINSZ, struct.pack("HHHH", 45, 60, 0, 0))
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
        while select.select([self.fd], [], [], 0.03)[0]:
            self.seen += os.read(self.fd, 65536)

    def close(self):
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
    exe = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else f"{ROOT}/target/release/ferruxe")
    os.makedirs(f"{ROOT}/target", exist_ok=True)
    base = tempfile.mkdtemp(prefix="bench-ui-", dir=f"{ROOT}/target")
    try:
        home, small, big = f"{base}/home", f"{base}/small", f"{base}/up/big"
        for d in (home, small, big):
            os.makedirs(d)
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
            p.send(b"l")
            opened.append(p.until(FIRST))
            p.close()
        report("R-04 abrir 100 000 entradas", opened)

        p = Program(exe, ["."], big, home)
        p.until(FIRST)
        keys = []
        for i in range(200):
            p.send(b"j" if i % 2 == 0 else b"k")
            keys.append(first(p))
        p.close()
        report("Tecla j/k con 100 000 entradas", keys)
    finally:
        shutil.rmtree(base)


def first(p):
    """Segundos hasta el primer byte de respuesta."""
    select.select([p.fd], [], [], 5)
    return time.perf_counter() - p.start


main()
