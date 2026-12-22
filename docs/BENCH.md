# Mediciones

Máquina: 24 hilos, 30 GB de memoria, btrfs sobre volumen cifrado (`/dev/mapper`),
Linux 7.2.11, Rust 1.97, compilación `release`.

## Interfaz (2026-12-22, `scripts/bench-ui.py`, caché caliente)

Tiempo desde que se lanza el programa o se escribe la tecla hasta que el texto
llega al pseudoterminal. No incluye lo que tarde la terminal en pintarlo.

```
R-06 arranque, primer fotograma                      mediana    2.12 ms   p99    3.20 ms   máx    3.20 ms   n=40
R-06 arranque, lista visible                         mediana    2.22 ms   p99    3.54 ms   máx    3.54 ms   n=40
R-04 abrir 100 000 entradas                          mediana   34.77 ms   p99   36.27 ms   máx   36.27 ms   n=15
Tecla j/k con 100 000 entradas                       mediana    0.46 ms   p99    0.79 ms   máx    1.01 ms   n=200
```

Metas: R-04 menos de 100 ms, R-06 menos de 50 ms. Las dos se cumplen.

R-01, R-02, R-03 y R-05 corresponden a la fase 2. La última fila no es R-05,
que exige una copia en marcha.
