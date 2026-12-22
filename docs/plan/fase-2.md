# Fase 2: Operar

Criterio de salida: todas las G y las C, `docs/BENCH.md` con R-01, R-02, R-03 y
R-05 (o el motivo de que falte alguna), y `fmt`, `clippy` y `test` limpios.

## Tareas

1. [x] `ops::sys`: llamadas al sistema detrás de una interfaz, para simular fallos.
2. [x] `ops::copy`: estrategia por fichero, huecos, metadatos.
3. [x] `ops::trash`: papelera de freedesktop.org por montaje.
4. [x] `ops::journal`: pasos invertibles; deshacer y rehacer con comprobación previa.
5. [x] `ops::engine`: árboles en paralelo, mover, conflictos, errores por fichero.
6. [x] `ops::queue`: cola por disco, pausa, cancelación, progreso, sincronización de extraíbles.
7. [x] `core`: registros, operadores, `.`, renombrar, crear, conflictos, panel de operaciones.
8. [x] `ui` y programa: diálogos, panel, portapapeles, salida con trabajos en marcha.
9. [x] `scripts/bench.sh`, mediciones y documentación.

## Sin medir ni probar

- El umbral de 4 MB entre ficheros pequeños y grandes.
- El aviso de «ya se puede desmontar», que necesita un USB real.
- R-01 se ha medido con 4 GB y no con 10.

## Qué prueba cubre cada criterio

- G-06 a G-12, G-14, G-15 y G-17: `tests/grammar.rs`, `gNN_…`. Las demás G, desde la fase 1.
- C-01 a C-10: `tests/ops.rs`, `cNN_…`. C-04 tiene además una con un disco
  pequeño de verdad, que se lanza con `cargo test --test ops -- --ignored` y
  necesita espacios de nombres de usuario.
- C-07 desde el teclado: `conflicts_are_asked_and_undone`, en `tests/grammar.rs`.
- R-01, R-02, R-03 y R-05: `docs/BENCH.md`.
- Mover árboles con directorios de solo lectura, propios y ajenos:
  `c01_moving_between_file_systems_…` y `moving_opens_only_…`, en `tests/ops.rs`.
