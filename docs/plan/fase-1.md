# Fase 1: Moverse

Criterio de salida: G-01 a G-05, G-13, G-16, G-18, capturas en 160×45, 90×30 y 60×20,
R-04 y R-06 medidos, y `fmt`, `clippy` y `test` limpios.

## Tareas

1. [x] Estructura del paquete, `CLAUDE.md`, `docs/SPEC.md`.
2. [x] `input`: teclas, notación `<c-x>`, mapa de teclas, analizador de la gramática completa.
3. [x] `fs`: listado con metadatos en paralelo, orden natural, filtro, vigilancia, tamaño de directorio.
4. [x] `core`: paneles, pestañas, historial, marcas, `f`/`F`, filtro `=`, Visual, menú de orden, efectos.
5. [x] `config`: TOML con errores por línea, temas en caliente, estado con escritura atómica.
6. [x] `preview`: texto con colores, árbol de directorio, ficha de binario; cancelable, con espera de 50 ms.
7. [x] `ui`: Miller, dos paneles, uno solo, barra de estado, continuaciones, tema e iconos.
8. [x] Programa: bucle por eventos, terminal restaurada siempre, editor en primer plano.
9. [x] Pruebas y medición de R-04 y R-06.

## Qué avisa de que llega más tarde

- Fase 2: `d y D p P al rl u Ctrl-r . cw cW I A cc yf yd F5 F6 F7 F8` y `Ctrl-w j`.
- Fase 3: `: / n N gb`, los atajos de usuario que empiezan por `:`, y las reglas
  `[commands]`, `[[open]]` y `[[preview]]`, que ya se leen y validan.

## Qué prueba cubre cada criterio

| Criterio | Prueba |
| --- | --- |
| G-01 a G-05, G-13, G-16, G-18 | `tests/grammar.rs`, funciones `g01_…` a `g18_…` |
| Ninguna secuencia provoca un `panic` | `no_sequence_of_keys_panics` (200 casos, con tamaños de terminal al azar) |
| Operadores interpretados, sin efecto | `operators_are_understood_and_announce_phase_2` |
| Capturas en 160×45, 90×30 y 60×20 | `tests/screens.rs`, funciones `screen_…` |
| Terminal restaurada: salida, SIGTERM, `panic`, `Ctrl-z` | `tests/terminal.rs` |
| Nombres con bytes y órdenes de shell al abrir el editor | `the_editor_gets_the_terminal_and_the_exact_name` |
| Errores de configuración con línea | `config::tests` |
| R-04 y R-06 | `scripts/bench-ui.py`, resultados en `docs/BENCH.md` |

## Sin prueba automática

- `s`, `,t` y `F3` comparten el mecanismo del editor, pero no tienen prueba propia.
- El cambio de tamaño se prueba en el estado, no con SIGWINCH en el pseudoterminal.
- No se ha probado a mano en una terminal real, ni la tecla `Ctrl-i` con el
  protocolo de kitty.
- La función `fe` para fish: no está instalado en esta máquina.
