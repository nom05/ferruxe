# Fase 8: Claude al lado

Criterio de salida: pasan todas las K de la sección 15, siguen pasando las demás
pruebas y `docs/BENCH.md` tiene K-20. Con `fmt`, `clippy` y `test` limpios. K-21 se
hace a mano, con el Claude Code de verdad.

## Tareas

Un commit por paso.

0. [x] Especificación: sección 15 y punto 8 en `docs/SPEC.md`, y lo que contradecían.
1. [x] Socket, saludo, permisos y limpieza, con un cliente de prueba. K-02, K-03, K-04.
2. [x] Un reloj en `core`, `state` y `wait`. K-06, K-07.
3. [ ] `ferruxe mcp`. K-05.
4. [ ] `go`, `mark` y `show_list`, sin estorbar. K-08, K-09, K-10, K-11, K-12, K-15, K-22.
5. [ ] `find`, `manual` y `practice`. K-13, K-14, K-16.
6. [ ] `:claude`, la pregunta inicial, `[claude] open` y dónde se abre. K-01, K-17, K-18.
7. [ ] El cursillo, los catálogos, el manual y las notas de la versión. K-19.
8. [ ] Medir K-20, probar lo que se pueda de K-21 y cerrar.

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
