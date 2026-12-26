# Fase 8b: Claude dentro de ferruxe

Criterio de salida: pasan todas las K de las secciones 15 y 16, siguen pasando las demás
pruebas y `docs/BENCH.md` tiene K-41. Con `fmt`, `clippy` y `test` limpios. K-21 se hace a
mano, con el Claude Code de verdad.

## Tareas

Un commit por paso. Primero se añade y al final se borra: así cada commit funciona.

0. [x] Especificación: sección 16 y punto 9 en `docs/SPEC.md`, y lo que contradecían.
1. [x] La disposición: fijo, flotante, tamaños y filas de cada panel. K-25, K-26, K-27.
2. [ ] El pseudoterminal y los dos hilos, con un programa de mentira.
3. [ ] `vt100` en el estado y el dibujo de sus celdas. K-34, K-35.
4. [ ] El foco y las teclas, y pegar. K-28, K-29, K-30, K-31, K-32, K-33.
5. [ ] `:claude` abre el recuadro. Empezar y acabar. K-17, K-37, K-38, K-40.
6. [ ] Esconder, los avisos, `window` y `toggle`. K-39, K-44.
7. [ ] Portapapeles, imágenes, `claude_window` y la `skill`. K-36, K-42, K-43.
8. [ ] Borrar lo que sobra y comprobar que sigue lo que tiene que quedarse. K-23.
9. [ ] Catálogos, manual, `DECISIONS.md` y notas de la versión. Medir K-41 y cerrar.

## Cómo

- `src/claude/pty.rs` toca el sistema: abre el pseudoterminal, lanza el programa y tiene los
  dos hilos. `src/core/window.rs` tiene lo puro: el analizador de `vt100`, el foco, el sitio y
  los tiempos. `src/ui/window.rs` lo dibuja.
- `core/layout.rs` calcula el recuadro con lo demás, y cada panel pasa a tener sus filas.
- La salida llega como un mensaje y las teclas salen como un `Effect`. El bucle principal da a
  `core` el evento original de `crossterm`, y `core` decide de quién es.
- Las pruebas del estado meten bytes a mano; las del programa entero usan un `claude` de
  mentira que escribe secuencias conocidas y apunta lo que recibe.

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
