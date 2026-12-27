# Fase 8c: al lado y en un multiplexor

Criterio de salida: pasan todas las X de la sección 17 y siguen pasando las demás pruebas,
con `fmt`, `clippy` y `test` limpios. X-18 se hace a mano, con el Claude Code de verdad.

## Tareas

Un commit por paso, en el orden de la sección 17.

0. [x] Especificación: sección 17 y punto 10 en `docs/SPEC.md`, y lo que contradecían.
1. [x] En cuál se está, y las órdenes de cada uno. X-07, X-20.
2. [x] `,t` y `,T`. X-03, X-08.
3. [x] `o` y `O`, y después el nvim de al lado. X-01, X-02, X-04, X-05, X-06.
4. [x] `--arrive` con el entorno, y separar la mudanza de `:claude`. X-10, X-11, X-12.
5. [x] `:multiplexer` en tmux, zellij y tuios, con sus avisos. X-09, X-13, X-14.
6. [x] Soltarse y salir. X-15, X-16, X-17.
7. [ ] El recuadro de Claude: `--session-id` y `--resume`. X-18.
8. [ ] El aviso por SSH. X-19.
9. [ ] Catálogos, manual, `DECISIONS.md` y notas de la versión.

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

Se rellena al acabar.
