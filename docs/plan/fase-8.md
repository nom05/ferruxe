# Fase 8: Claude al lado

Criterio de salida: pasan todas las K de la sección 15, siguen pasando las demás
pruebas y `docs/BENCH.md` tiene K-20. Con `fmt`, `clippy` y `test` limpios. K-21 se
hace a mano, con el Claude Code de verdad.

## Tareas

Un commit por paso.

0. [x] Especificación: sección 15 y punto 8 en `docs/SPEC.md`, y lo que contradecían.
1. [x] Socket, saludo, permisos y limpieza, con un cliente de prueba. K-02, K-03, K-04.
2. [x] Un reloj en `core`, `state` y `wait`. K-06, K-07.
3. [x] `ferruxe mcp`. K-05.
4. [x] `go`, `mark` y `show_list`, sin estorbar. K-08, K-09, K-10, K-11, K-12, K-15, K-22.
5. [x] `find`, `manual` y `practice`. K-13, K-14, K-16.
6. [x] `:claude`, la pregunta inicial, `[claude] open` y dónde se abre. K-01, K-17, K-18.
7. [x] El cursillo, los catálogos, el manual y las notas de la versión. K-19.
8. [x] Medir K-20, probar lo que se pueda de K-21 y cerrar.

## Cómo

- `src/claude/` tiene lo que toca el sistema: `server` (socket), `mcp` (la suborden),
  `find`, `practice`, `open` (dónde se abre) y `manual`. `core/claude.rs` decide.
- Una petición llega como `Message::Claude` y sale como `Effect::Claude`. Lo que hay que
  mirar en el disco (si una ruta existe, si está dentro del límite) lo hace un hilo, y al
  volver la respuesta se comprueba otra vez que el usuario no está haciendo nada.
- `core` no lee el reloj: el bucle principal le dice la hora, y él dice cuándo quiere que
  se le despierte. Así las pruebas adelantan el tiempo sin esperar.
- La revisión solo se calcula cuando alguien la pide: una tecla no cuesta más.
- Si el usuario pulsa una tecla mientras se lee lo que ha pedido Claude, gana el usuario:
  el cambio se abandona y la tecla actúa sobre lo que se ve.
- Escribir al cliente lo hace otro hilo, con límite de tiempo y de peticiones a medias.
- Las pruebas nuevas ponen `confine` en su carpeta temporal.

## Qué prueba cubre cada criterio

Las pruebas llevan el criterio en el nombre (`k06_…`). Dónde están:

| Criterio | Dónde |
| --- | --- |
| K-01 | `tests/claude_program.rs`, `tests/claude_socket.rs` |
| K-02 | `tests/claude_socket.rs`; al salir, con SIGTERM y SIGHUP, `tests/claude_program.rs` |
| K-03, K-04 | `tests/claude_socket.rs`, `src/claude/wire.rs` |
| K-05 | `tests/claude_mcp.rs` |
| K-06 a K-12, K-15, K-16, K-22 | `tests/claude.rs` |
| K-13 | `tests/claude.rs`, `src/claude/find.rs` |
| K-14 | `tests/claude.rs`, `src/claude/practice.rs` |
| K-17 | `tests/claude_program.rs`, `src/claude/open.rs` |
| K-18 | `tests/claude_program.rs` |
| K-19 | `tests/claude.rs`, módulo `course` |
| K-20 | `scripts/bench-ui.py`, en `docs/BENCH.md` |
| K-21 | A mano. Ver abajo |
| K-23 | `tests/claude.rs`, `tests/claude_program.rs`, `src/claude/wrap.rs`, `src/claude/open.rs` |
| K-24 | `tests/claude.rs`, `tests/claude_program.rs`, `src/config/mod.rs` |

## K-21: qué se ha probado y qué falta

Con Claude Code 2.1.358 de verdad, en modo `-p`, y ferruxe confinado en `/tmp`:

- [x] Solo tiene `Skill` y las ocho herramientas de ferruxe.
- [x] El ejemplo del principio: encuentra los dos vídeos y los abre como lista.
- [x] Las lecciones 1 y 3 completas, dos veces, con un guion que pulsa las teclas.
- [x] Con un `claude` de mentira, `:claude curso` abre el panel con todas las opciones en
  zellij 0.46.2, tmux 3.8a y GNU screen 5.0.4, y en tmux dentro de screen con
  `multiplexer = "screen"`. En tmux y screen, también con `$`, `^`, `\` y espacios en la ruta.
- [x] K-23: fuera de todo, `:claude` abre los tres de verdad con ferruxe dentro y un
  `claude` de mentira al lado; `u` deshace allí un `dd` de antes, `ZZ` cierra el
  multiplexor, y al cerrar la ventana no queda ningún proceso.
- [ ] Todo junto y a mano, con la ventana interactiva de Claude Code, en los tres.
  Con `scripts/sandbox.sh --release --claude [zellij|tmux|screen]`.

GNU screen, `[claude] multiplexer` y la mudanza a un multiplexor (K-23) se añadieron al
acabar la fase, a petición del usuario.
