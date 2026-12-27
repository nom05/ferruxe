# Fase 8c: al lado y en un multiplexor

Criterio de salida: pasan todas las X de la sección 17 y siguen pasando las demás pruebas,
con `fmt`, `clippy` y `test` limpios. X-18 se ha hecho a mano, con el Claude Code de verdad.

## Tareas

Un commit por paso, en el orden de la sección 17.

0. [x] Especificación: sección 17 y punto 10 en `docs/SPEC.md`, y lo que contradecían.
1. [x] En cuál se está, y las órdenes de cada uno. X-07, X-20.
2. [x] `,t` y `,T`. X-03, X-08.
3. [x] `o` y `O`, y después el nvim de al lado. X-01, X-02, X-04, X-05, X-06.
4. [x] `--arrive` con el entorno, y separar la mudanza de `:claude`. X-10, X-11, X-12.
5. [x] `:multiplexer` en tmux, zellij y tuios, con sus avisos. X-09, X-13, X-14.
6. [x] Soltarse y salir. X-15, X-16, X-17.
7. [x] El recuadro de Claude: `--session-id` y `--resume`. X-18.
8. [x] El aviso por SSH. X-19.
9. [x] Catálogos, manual, `DECISIONS.md` y notas de la versión.

## Cómo

- `src/multiplexer/` toca el sistema: `mod.rs` sabe en cuál se está y compone sus órdenes,
  `side.rs` abre al lado y habla con el nvim, y `travel.rs` (el `claude/wrap.rs` de antes) muda
  ferruxe. Componer una orden es una función pura, que se prueba sin lanzar nada.
- `core` solo elige los ficheros y pide `Effect::Beside`. No sabe de multiplexores: si no hay
  ninguno, `App` hace lo de la columna «Fuera».
- Las pruebas de siempre usan programas de mentira que apuntan lo que reciben. Las de los
  multiplexores de verdad (`tests/multiplexers_real.rs`) tienen su propio `HOME`,
  `XDG_RUNTIME_DIR` y servidor, y van con `#[ignore]`: en otra máquina pueden no estar.

## Qué prueba cubre cada criterio

`m` es `tests/multiplexer.rs`; `real`, `tests/multiplexers_real.rs` (con `-- --ignored`); `c`,
`tests/claude_program.rs`; `mod`, `side` y `travel`, las de `src/multiplexer/`.

| Criterio | Dónde |
| --- | --- |
| X-01 | `m`: `x01_…` |
| X-02 | `m`: `x02_names_arrive_whole`; `mod`: `x02_…`; `real`: `x02_…_keeps_the_names` |
| X-03 | `m`, `mod`, `side`: `x03_…`; `real`: `x03_…_opens_shells` |
| X-04 | `m`: `x04_…`; `real`: `x04_…_edits_at_the_side` |
| X-05 | `m`: `x05_…`, con un nvim de mentira: el de verdad contesta hasta con una pregunta en pantalla |
| X-06 | `m`, `side`: `x06_…` |
| X-07 | `mod`: `x07_…`; `m`: `x03_outside_and_in_screen_…`; `real`: `x07_…` |
| X-08 | `m`: `x08_…` |
| X-09 | `m`, `travel`: `x09_…`; `real`: `x09_…_goes_and_ends`; `tests/terminal.rs`: `x09_…` |
| X-10 | `tests/claude.rs`: `x10_…`; `m`: `x10_all_of_it_travels` |
| X-11 | `m`, `travel`: `x11_…`; `real`: `x11_…_finds_an_old_server` |
| X-12 | `m`: `x12_…`; `real`: `x09_…` |
| X-13 | `m`: `x13_…`; `c`: `x13_claude_is_not_cut_short` |
| X-14 | `m`: `x14_…`; `c`: `x18_if_it_cannot_be_…` |
| X-15 | `m`: `x15_…`; `real`: `x15_…_detaches`, `x15_…_outlives_the_connection`, `x15_…_comes_back` |
| X-16 | `m`: `x16_…`; `real`: `x09_…` y el final de `x04_…` |
| X-17 | `m`: `x12_…` y `x15_…`; `real`: `x09_…` |
| X-18 | `c`: `x18_…`, con un Claude Code de mentira. Con el de verdad lo ha probado el usuario el 2026-12-27 |
| X-19 | `m`, `mod`: `x19_…`; y a mano, copiando 2 GB desde un disco de 10 MB/s |
| X-20 | `m`: `x20_…`; R-06 medido: 4,7 ms, igual que la fase 8b en la misma máquina |
| X-21 | `m`: `x21_…`; `src/open/editor.rs`: `x21_…`; `real`: `x21_…_knows_a_launcher` |
| X-22, X-23 | `c`: `x22_…`, `x23_…`, con un Claude Code de mentira. Con el de verdad lo ha probado el usuario el 2026-12-27. Añadidos en la 0.2.1 |
