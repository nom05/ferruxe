# Fase 8b: Claude dentro de ferruxe

Criterio de salida: pasan todas las K de las secciones 15 y 16, siguen pasando las demás
pruebas y `docs/BENCH.md` tiene K-41. Con `fmt`, `clippy` y `test` limpios. K-21 se hace a
mano, con el Claude Code de verdad.

## Tareas

Un commit por paso. Primero se añade y al final se borra: así cada commit funciona.

0. [x] Especificación: sección 16 y punto 9 en `docs/SPEC.md`, y lo que contradecían.
1. [x] La disposición: fijo, flotante, tamaños y filas de cada panel. K-25, K-26, K-27.
2. [x] El pseudoterminal y los dos hilos, con un programa de mentira.
3. [x] `vt100` en el estado y el dibujo de sus celdas. K-34, K-35.
4. [x] El foco y las teclas, y pegar. K-28, K-29, K-30, K-31, K-32, K-33.
5. [x] `:claude` abre el recuadro. Empezar y acabar. K-17, K-37, K-38, K-40.
6. [x] Esconder, los avisos, `window` y `toggle`. K-39, K-44.
7. [x] Portapapeles, imágenes, `claude_window` y la `skill`. K-36, K-42, K-43.
8. [x] Borrar lo que sobra y comprobar que sigue lo que tiene que quedarse. K-23.
9. [x] Catálogos, manual, `DECISIONS.md` y notas de la versión. Medir K-41 y cerrar.
10. [x] Añadido a petición del usuario al acabar: el selector de modelo y esfuerzo y el
    saludo. K-45, K-46.

## Cómo

- `src/claude/pty.rs` toca el sistema: abre el pseudoterminal, lanza el programa y tiene los
  dos hilos. `src/core/window.rs` tiene lo puro: el analizador de `vt100`, el foco, el sitio y
  los tiempos. `src/ui/window.rs` lo dibuja.
- `core/layout.rs` calcula el recuadro con lo demás, y cada panel pasa a tener sus filas.
- La salida llega como un mensaje y las teclas salen como un `Effect`. El bucle principal da a
  `core` el evento original de `crossterm`, y `core` decide de quién es.
- Las pruebas del estado meten bytes a mano; las del programa entero usan un `claude` de
  mentira que escribe secuencias conocidas y apunta lo que recibe.

## Qué prueba cubre cada criterio

Las pruebas llevan el criterio en el nombre. `window` es `tests/window.rs`; `programa`,
`tests/claude_program.rs`, que abre ferruxe entero en un pseudoterminal.

| Criterio | Dónde |
| --- | --- |
| K-17 | programa: `k17_…` (cuatro), con espacios, comillas y `$` en las rutas; window: `k17_…` (tres); `open.rs`: `k17_the_place_of_the_command_must_be_clear` |
| K-21 | A mano. Ver abajo |
| K-23 | `tests/claude.rs`: `k23_…`; `wrap.rs`. Las del programa se borraron con la mudanza de `:claude` |
| K-25 | window: `k25_screens`, `k25_k26_the_fixed_place_is_the_lower_half_of_the_right` |
| K-26 | window: `k26_…` |
| K-27 | window: `k27_each_pane_scrolls_by_its_own_rows` |
| K-28 | window: `k28_…` |
| K-29 | window: `k29_…` |
| K-30 | window: `k30_…` |
| K-31 | `tests/claude.rs`: `k31_…` |
| K-32 | `src/input/terminal.rs`: `k32_the_bytes_of_the_keys`; window: `k32_…` |
| K-33 | `src/input/terminal.rs`: `k33_…`; window: `k33_…` |
| K-34 | window: `k34_…`; `tests/pty.rs`: `k34_…` |
| K-35 | window: `k35_…`, con `proptest` |
| K-36 | window: `k36_the_clipboard` |
| K-37 | window: `k37_…`; programa: `k37_…`; `tests/pty.rs`: `k37_…` |
| K-38 | programa: `k38_nobody_is_left`; `tests/pty.rs`: `k38_…`; window: `k38_…` |
| K-39 | window: `k39_…` |
| K-40 | programa: `k40_…`; `tests/pty.rs`: `k40_what_nobody_takes_has_a_limit`; window: `k40_…` |
| K-41 | `scripts/bench-ui.py --window`, en `docs/BENCH.md` |
| K-42 | window: `k42_…` |
| K-43 | `tests/claude.rs`: `k43_…` |
| K-44 | window: `k44_…` |
| K-45 | window: `k45_…`; `config`: `k45_the_effort_is_one_of_five`, `k45_what_is_picked_outlives_other_sessions`; programa: `k17_claude_code_gets_its_options_wherever_it_opens`, `k18_…` |
| K-46 | window: `k46_…`; programa: `k17_claude_code_gets_its_options_wherever_it_opens` |

## K-21: qué se ha probado y qué falta

Con Claude Code 2.1.358 de verdad, sin cuenta y con un HOME nuevo, dentro de tmux 3.8a:

- [x] Se abre en el recuadro a 160×45, se lee entero y responde a las flechas.
- [x] `Ctrl-w h`, `Alt-c` y `Ctrl-w f` hacen lo suyo, y al flotar se recoloca.
- [x] Al salir con `ZQ` no queda ningún proceso.
- [x] El modelo y el esfuerzo elegidos salen en su cabecera, con el saludo debajo, y su
  `settings.json` no cambia. En un HOME nuevo, la primera vez lo tapa un aviso suyo.
- [ ] Con tu cuenta: que solo tenga `Skill` y las ocho herramientas, el ejemplo de la
  sección 15 y las lecciones 1 y 3, con el recuadro fijo y flotante, y dentro de tmux. Con
  `scripts/sandbox.sh --release --claude`.

## Qué se ha comprobado antes de escribir esto

Con Claude Code 2.1.358, `vt100` 0.18.1, un programa de prueba en Rust y respuestas simuladas de la API. Falta probarlo con un modelo de verdad (K-21).

- Se lee bien en 52×19, 43×12 y 41×11, y se recoloca al cambiar de tamaño. En 34×11 funciona, pero se ven unas seis líneas.
- Abierto desde el `:claude` de la rama `fase-8`, ofrece `Skill` y las ocho herramientas, y una llamada a `state` va y vuelve.
- Claude Code arranca sin que nadie conteste a sus consultas a la terminal.
- `Ctrl-z` lo suspende de verdad: escribe «Run `fg` to bring it back» y deja de responder.
- Pegar dos líneas entre marcas no las envía. `Alt-Intro` y `Mayús-Intro` añaden una línea.
- `/copy` usa OSC 52. Sin foco, desaparece su cursor.
- Mientras trabaja, la pantalla cambia varias veces por segundo; al acabar, se para.
- Al cerrar el pseudoterminal, salió en 0,05 s y se llevó su servidor MCP.
