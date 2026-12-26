# Mediciones

Máquina: 24 hilos, 30 GB de memoria, btrfs sobre volumen cifrado (`/dev/mapper`),
Linux 7.2.11, Rust 1.97, compilación `release`.

## Claude dentro de ferruxe (K-41, 2026-12-26, `scripts/bench-ui.py --window --confine --tmp`)

A 160×45, con dos paneles y el recuadro fijo a la vista. Dentro, un programa de mentira
repinta toda su pantalla en colores sin parar, que es mucho más de lo que hace Claude Code.
La tecla se mide desde que se pulsa hasta que la lee ese programa. Mediana · p99:

| Medida | Resultado | Meta |
| --- | --- | --- |
| K-41 tecla hasta el programa, que no para de escribir | 3,60 · 5,15 ms | 16 ms |
| K-41 tecla hasta el programa, en silencio | 0,20 · 0,90 ms | 16 ms |
| R-04 abrir 100 000 entradas | 76,87 · 93,79 ms | 100 ms |
| R-05 copiando 200 000 de 4 KB | 3,43 · 5,74 ms | 16 ms |
| R-05 copiando 2 GB | 3,73 · 5,85 ms | 16 ms |
| R-06 arranque, lista visible | 5,50 · 7,34 ms | 50 ms |

Todas dentro de su meta. La más justa es R-04: con el recuadro abierto y ese programa se
queda a 6 ms. R-06 no puede cambiar por el recuadro, que al arrancar no existe.

El binario pasa de 12 278 728 a 12 459 680 bytes: 181 KB más, un 1,5 %.

## Claude al lado (K-20, 2026-12-26, `scripts/bench-ui.py --confine --tmp`)

Con Linux 7.3.9. Va en `/tmp`, que está en memoria, y con `confine` ahí: sirve para
comparar una columna con la otra, no con las medidas de abajo, que son en disco. En
memoria se copian 200 000 ficheros en vez de 50 000, o la copia acaba antes de medir. Con
`--claude`, un cliente pide `state` cada 100 ms. Una pasada de cada, seguidas; mediana · p99:

| Medida | Sin cliente | Con cliente | Meta |
| --- | --- | --- | --- |
| R-04 abrir 100 000 entradas | 63,35 · 68,47 ms | 58,20 · 70,21 ms | 100 ms |
| Tecla j/k con 100 000 entradas | 0,33 · 1,13 ms | 0,45 · 3,72 ms | |
| V-24 abrir una lista de 10 000 rutas | 29,72 · 31,70 ms | 30,41 · 32,52 ms | 100 ms |
| V-24 tecla j/k en esa lista | 0,38 · 0,66 ms | 0,65 · 1,59 ms | 16 ms |
| R-05 copiando 200 000 de 4 KB | 0,17 · 0,36 ms | 0,18 · 0,41 ms | 16 ms |
| R-05 copiando 2 GB | 0,19 · 1,11 ms | 0,21 · 1,12 ms | 16 ms |

R-06, el arranque, da lo mismo (3,5 · 5,8 y 3,5 · 5,3 ms): entonces no hay nadie conectado.
La tecla que más tarda es la que coincide con una pregunta en una carpeta de 100 000.

`state` con 10 000 entradas y 200 marcados, una pregunta cada 5 ms, en tres pasadas de
`--state`: mediana de 1,1 a 1,2 ms y máximo de 3,1. La meta es menos de 20 ms.

## Listas (2026-12-25, `scripts/bench-ui.py`, caché caliente)

Al acabar la fase 7, con Rust 1.97. La lista de V-24 son 10 000 ficheros de 1000
directorios que escribe `cat` con `%u`: el tiempo cuenta desde `Enter`, así que
incluye ejecutar la orden.

```
R-06 arranque, primer fotograma                      mediana    4.14 ms   p99    5.83 ms   n=40
R-06 arranque, lista visible                         mediana    4.29 ms   p99    6.02 ms   n=40
R-04 abrir 100 000 entradas                          mediana   53.43 ms   p99   54.26 ms   n=15
Tecla j/k con 100 000 entradas                       mediana    0.39 ms   p99    0.79 ms   n=200
V-24 abrir una lista de 10 000 rutas                 mediana   34.31 ms   p99   36.58 ms   n=15
V-24 tecla j/k en esa lista                          mediana    0.46 ms   p99    0.91 ms   n=200
R-05 tecla mientras se copian 50 000 de 4 KB         mediana    0.23 ms   p99    0.92 ms   n=513
R-05 tecla mientras se copian 2 GB                   mediana    0.15 ms   p99    0.81 ms   n=2012
```

Metas de V-24: menos de 100 ms y menos de 16 ms (p99). Se cumplen, y las de R-04,
R-05 y R-06 también. R-04 y R-06 salen algo más lentos que en las medidas de abajo,
pero no por las listas: el código de antes de la fase (`567a76b`), medido el mismo día
en tres pasadas alternas, da lo mismo (R-04, 51 a 53 ms frente a 53 a 54; R-06, 4,2 a
5,0 ms frente a 4,0 a 4,3). La tecla con 100 000 entradas sí sube un poco: medianas
de 0,42 a 0,49 ms antes y de 0,52 a 0,75 ahora.

### Con el seguimiento de lo que renombra otro programa (V-26, mismo día)

```
R-06 arranque, primer fotograma                      mediana    4.36 ms   p99    6.00 ms   n=40
R-06 arranque, lista visible                         mediana    4.53 ms   p99    6.81 ms   n=40
R-04 abrir 100 000 entradas                          mediana   52.79 ms   p99   54.61 ms   n=15
Tecla j/k con 100 000 entradas                       mediana    0.47 ms   p99    0.78 ms   n=200
V-24 abrir una lista de 10 000 rutas                 mediana   35.46 ms   p99   36.19 ms   n=15
V-24 tecla j/k en esa lista                          mediana    0.51 ms   p99    1.60 ms   n=200
R-05 tecla mientras se copian 50 000 de 4 KB         mediana    0.26 ms   p99    0.90 ms   n=512
R-05 tecla mientras se copian 2 GB                   mediana    0.22 ms   p99    0.86 ms   n=98
```

Una pasada: todas siguen dentro de su meta. Seguir a un fichero en una lista de 10 000,
con todos marcados, ocupa el hilo de la interfaz 5,6 ms de mediana y 6,6 como mucho; si
la lista se había leído antes del aviso, 6,5 y 7,8 (60 cambios de cada, con una prueba
suelta que no está en el repositorio).

### Con `confine` (T-14, `scripts/bench-ui.py --confine`, mismo día)

Una pasada de cada, seguidas y con el mismo ejecutable. Sin `confine`:

```
R-06 arranque, primer fotograma                      mediana    1.88 ms   p99    5.70 ms   n=40
R-06 arranque, lista visible                         mediana    1.95 ms   p99    5.89 ms   n=40
R-04 abrir 100 000 entradas                          mediana   48.91 ms   p99   55.82 ms   n=15
Tecla j/k con 100 000 entradas                       mediana    0.47 ms   p99    0.94 ms   n=200
V-24 abrir una lista de 10 000 rutas                 mediana   31.58 ms   p99   33.97 ms   n=15
V-24 tecla j/k en esa lista                          mediana    0.55 ms   p99    1.61 ms   n=200
R-05 tecla mientras se copian 50 000 de 4 KB         mediana    0.20 ms   p99    1.11 ms   n=85
R-05 tecla mientras se copian 2 GB                   mediana    0.22 ms   p99    1.84 ms   n=208
```

Con `confine`:

```
R-06 arranque, primer fotograma                      mediana    4.03 ms   p99    5.61 ms   n=40
R-06 arranque, lista visible                         mediana    4.20 ms   p99    5.80 ms   n=40
R-04 abrir 100 000 entradas                          mediana   41.88 ms   p99   62.58 ms   n=15
Tecla j/k con 100 000 entradas                       mediana    0.43 ms   p99    0.86 ms   n=200
V-24 abrir una lista de 10 000 rutas                 mediana   43.76 ms   p99   47.72 ms   n=15
V-24 tecla j/k en esa lista                          mediana    0.43 ms   p99    0.72 ms   n=200
R-05 tecla mientras se copian 50 000 de 4 KB         mediana    0.17 ms   p99    0.40 ms   n=179
R-05 tecla mientras se copian 2 GB                   mediana    0.26 ms   p99    2.12 ms   n=178
```

R-04, R-05, R-06 y V-24 siguen dentro de su meta. Donde más se nota es al abrir la lista
de 10 000 rutas, unos 12 ms más: hay que mirar dónde está de verdad cada uno de sus 1000
directorios. El arranque sale 2 ms más lento, pero queda en los 4 ms que daban las
medidas de arriba sin `confine`: con una pasada no se sabe cuánto es del límite. En la
copia de 2 GB el límite es `/`, el único que tiene dentro el disco y `/dev/shm`.

## Interfaz (2026-12-22, `scripts/bench-ui.py`, caché caliente)

Tiempo desde que se lanza el programa o se escribe la tecla hasta que el texto
llega al pseudoterminal. No incluye lo que tarde la terminal en pintarlo.

```
R-06 arranque, primer fotograma                      mediana    1.60 ms   p99    3.87 ms   máx    3.87 ms   n=40
R-06 arranque, lista visible                         mediana    1.77 ms   p99    4.01 ms   máx    4.01 ms   n=40
R-04 abrir 100 000 entradas                          mediana   44.28 ms   p99   47.00 ms   máx   47.00 ms   n=15
Tecla j/k con 100 000 entradas                       mediana    0.36 ms   p99    1.16 ms   máx    1.40 ms   n=200
R-05 tecla mientras se copian 50 000 de 4 KB         mediana    0.14 ms   p99    0.28 ms   máx    0.37 ms   n=349
R-05 tecla mientras se copian 2 GB                   mediana    0.22 ms   p99    4.59 ms   máx    5.37 ms   n=141
```

Metas: R-04 menos de 100 ms, R-05 menos de 16 ms (p99), R-06 menos de 50 ms. Se
cumplen las tres. R-05 mide la copia en marcha: lo que se escribe en los 250 ms
siguientes a `p` espera a su resultado, a propósito (véase `DECISIONS.md`).

Al acabar la fase 5, con los catálogos de los cuatro idiomas (L-07):

```
R-06 arranque, primer fotograma                      mediana    2.53 ms   p99    4.88 ms
R-06 arranque, lista visible                         mediana    2.60 ms   p99    5.01 ms
R-04 abrir 100 000 entradas                          mediana   44.36 ms   p99   45.45 ms
Tecla j/k con 100 000 entradas                       mediana    0.48 ms   p99    1.25 ms
R-05 tecla mientras se copian 50 000 de 4 KB         mediana    0.16 ms   p99    0.64 ms
R-05 tecla mientras se copian 2 GB                   mediana    0.11 ms   p99    1.11 ms
```

Al acabar la fase 3, con la configuración de fábrica:

```
R-06 arranque, primer fotograma                      mediana    2.20 ms   p99    7.54 ms
R-06 arranque, lista visible                         mediana    2.34 ms   p99    7.70 ms
R-04 abrir 100 000 entradas                          mediana   43.22 ms   p99   55.49 ms
Tecla j/k con 100 000 entradas                       mediana    0.33 ms   p99    1.25 ms
R-05 tecla mientras se copian 50 000 de 4 KB         mediana    0.15 ms   p99    0.23 ms
R-05 tecla mientras se copian 2 GB                   mediana    0.11 ms   p99    0.37 ms
```

Al acabar la fase 4, con la configuración de fábrica:

```
R-06 arranque, primer fotograma                      mediana    2.74 ms   p99    3.84 ms
R-06 arranque, lista visible                         mediana    2.88 ms   p99    4.04 ms
R-04 abrir 100 000 entradas                          mediana   42.96 ms   p99   49.00 ms
Tecla j/k con 100 000 entradas                       mediana    0.35 ms   p99    1.11 ms
R-05 tecla mientras se copian 50 000 de 4 KB         mediana    0.14 ms   p99    0.39 ms
R-05 tecla mientras se copian 2 GB                   mediana    0.15 ms   p99    0.93 ms
```

Buscador difuso, 202 040 entradas en `/tmp`, caché caliente (no tiene meta):
primeros resultados a los 2,5 ms, árbol completo a los 164 ms, cada consulta
entre 7 y 31 ms, fuera del hilo de la interfaz.

## Binario estático (2026-12-23, `scripts/bench-ui.py`, caché caliente)

El de la release (musl) frente al normal (glibc), medidos uno detrás del otro.
Mediana y percentil 99:

| | glibc | musl | Meta |
| --- | --- | --- | --- |
| R-06 arranque, lista visible | 2,29 · 13,32 ms | 4,47 · 5,51 ms | 50 ms |
| R-04 abrir 100 000 entradas | 38,21 · 44,04 ms | 44,68 · 52,51 ms | 100 ms |
| R-05 copiando 50 000 de 4 KB | 0,14 · 0,45 ms | 0,19 · 0,38 ms | 16 ms |
| R-05 copiando 2 GB | 0,16 · 1,45 ms | 0,23 · 1,13 ms | 16 ms |

musl es algo más lento, pero se cumplen todas. Sin medir: la copia (R-01 a R-03)
con musl, y nada en ARM64, porque no hay una máquina.

## Copia (2026-12-22, `scripts/bench.sh`)

Cinco repeticiones más una de calentamiento, alternando quién va primero. «Con
sync» incluye un `sync -f` del destino para todos. Entre corchetes, mínimo y
máximo. El motor se mide con `examples/copy`, sin la interfaz.

```
R-01, 4 GB copiando los datos (--reflink=never), caché caliente
cp        copia   2711.4 ms (1.00×)   con sync   5289.4 ms (1.00×)  [3411–7978]
ferruxe   copia   1894.4 ms (0.70×)   con sync   3606.6 ms (0.68×)  [3048–4536]

R-02, 50 000 ficheros de 4 KB, caché caliente
cp -r     copia    506.4 ms (1.00×)   con sync    630.6 ms (1.00×)  [613–834]
ferruxe   copia    483.0 ms (0.95×)   con sync    603.3 ms (0.96×)  [533–656]

R-02, lo mismo sin reflink
cp -r     copia    752.6 ms (1.00×)   con sync    833.5 ms (1.00×)  [824–857]
ferruxe   copia    563.8 ms (0.75×)   con sync    677.0 ms (0.81×)  [544–785]

R-02, caché fría (COLD=1)
cp -r     copia    502.1 ms (1.00×)   con sync   1014.1 ms (1.00×)  [865–1562]
ferruxe   copia    452.3 ms (0.90×)   con sync    949.9 ms (0.94×)  [712–1445]

R-02, caché fría y sin reflink
cp -r     copia   4626.6 ms (1.00×)   con sync   5273.2 ms (1.00×)  [4604–6140]
ferruxe   copia   1712.4 ms (0.37×)   con sync   2123.6 ms (0.40×)  [1830–2309]

R-03, 40 GB en el mismo volumen btrfs
cp        copia      2.2 ms (1.00×)   con sync      5.2 ms (1.00×)  [5–5]
ferruxe   copia      2.6 ms (1.23×)   con sync      6.0 ms (1.14×)  [5–7]
```

- **R-01** (≤ 5 % más lento que `cp`): se cumple con **4 GB, no con los 10 GB de
  la meta**: con unos 16 GB de memoria disponible, el original no cabía en caché
  junto a la copia. El disco varía mucho entre pasadas, así que no hay que leer
  el 0,68× como una ventaja: en pasadas sueltas de 1 GB los dos iban a la par,
  con ferruxe entre un 2 % y un 8 % por detrás.
- **R-02** (igual o más rápido que `cp -r`): se cumple. Con reflink la diferencia
  es menor que el ruido; sin él, clara. `cp -r` no conserva fechas ni atributos,
  y ferruxe sí.
- **R-03** (menos de 100 ms): se cumple. El fichero son 40 tramos que comparten
  el mismo GB, para no escribir 40; uno con más tramos tardaría algo más.
- La caché fría se consigue con `posix_fadvise`, sin privilegios. Vacía los datos,
  pero no los metadatos.

### vifm 0.14.4 (`set syscalls`)

```
Un fichero de 1 GB
ferruxe   copia    140.7 ms   con sync    406.2 ms  [382–1979]
vifm      copia   9769.4 ms   con sync   9783.9 ms  [8532–12829]

5000 ficheros de 4 KB
ferruxe   copia     45.8 ms   con sync    125.9 ms  [108–132]
vifm      copia   5113.7 ms   con sync   5205.0 ms  [5143–6298]
```

El tiempo de vifm incluye arrancar y cerrar su interfaz en un pseudoterminal, y
el de ferruxe solo el motor: no es una comparación justa del todo.

### Elección de parámetros

`scripts/bench.sh threads`; tiempo con sync respecto a un hilo:

| Hilos | 20 000 × 4 KB | 20 000 × 4 KB sin reflink | 1000 × 1 MB sin reflink (n=3) |
| --- | --- | --- | --- |
| 2 | 0,91 | 1,28 | 2,02 |
| 4 | 0,58 | 0,75 | 1,23 |
| 8 | 0,64 | 0,87 | 0,71 |
| 16 | 0,91 | 0,92 | 0,61 |

Se usan **4**. En la última columna manda el ruido del disco: sin contar la
sincronización, 4 hilos también son los más rápidos (0,38×).

- **Búfer de 1 MB:** medido con `dd` sobre 1 GB, de 256 KB a 4 MB no hay
  diferencia; con 64 KB la sincronización tarda cuatro veces más.
- **Umbral de 4 MB** entre ficheros pequeños y grandes: **sin medir**; es una
  elección prudente.
