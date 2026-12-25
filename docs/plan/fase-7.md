# Fase 7: Listas operables

Criterio de salida: pasan todas las V de la sección 14, siguen pasando las demás
pruebas (se reescriben solo las de la ventana antigua de `Ctrl-q`, `%u` y
`:compare`) y `docs/BENCH.md` tiene V-24. Con `fmt`, `clippy` y `test` limpios.

## Tareas

1. [x] Especificación: sección 14 y punto 7 en `docs/SPEC.md`.
2. [x] Cambio interno, en un commit propio y sin cambiar ningún comportamiento: `Source`
   (carpeta, archivo o lista), historial de orígenes y ficheros por su ruta completa.
3. [x] Las listas en `core` y su lectura en un hilo (`fs::gather`). V-04, V-07, V-17, V-20.
4. [x] De dónde salen: `Ctrl-q`, `%u` y `:compare`. V-01, V-02, V-03.
5. [x] Teclas `gf`, `gh` y `zd`; marcas y paneles. V-15, V-16, V-22.
6. [x] Operar: comprobar antes, directorio con su contenido, dónde no se pega. V-05,
   V-06, V-08, V-09, V-11, V-19.
7. [x] Nombres repetidos. V-10.
8. [x] Renombrar, en la fila y en bloque, y seguir a lo renombrado. V-12, V-13, V-14.
9. [x] Macros y vigilancia de las filas visibles. V-18, V-21.
10. [x] Pantalla: título, carpeta atenuada, signos y columna izquierda. V-23.
11. [x] Prueba de propiedades. V-25.
12. [x] Catálogos, manual, decisiones y notas de la versión.
13. [x] Medir V-24, R-04, R-05 y R-06.
14. [x] Seguir a los ficheros que renombra otro programa (`fs::watch`, `core::files`) y
    volver a medir. V-26.

## Cómo

- `State` guarda las listas y los paneles y sus historiales las nombran por un
  número: renombrar o quitar una entrada se hace en un solo sitio.
- Una entrada de una lista lleva su carpeta (`Entry::dir`). El nombre sigue siendo
  solo el nombre.
- La lista recuerda todas sus rutas. Un hilo lee cuáles existen, y esas se enseñan.
- Las operaciones hechas desde una lista llevan sus ficheros a comprobar, y el
  motor no toca nada si falta alguno.

## Qué prueba cubre cada cosa

El nombre de cada prueba empieza por el identificador.

| Id | Pruebas |
| --- | --- |
| V-01 a V-22 | `tests/lists.rs` |
| V-02 y V-18, con el programa de verdad | `tests/terminal.rs` |
| V-10, cómo se numeran | `src/ops/engine.rs` |
| V-14, seguir a lo renombrado | `src/core/files.rs` |
| V-23 | `tests/screens.rs` (`files_…`) |
| V-24 | `docs/BENCH.md`, con `scripts/bench-ui.py` |
| V-25 | `tests/lists.rs`; el 2026-12-25, además, 1600 secuencias con `PROPTEST_CASES`, y otras 1520 con cambios de nombre desde fuera |
| V-26 | `tests/lists.rs` y `src/fs/watch.rs` |
| V-26, con el programa de verdad | `tests/terminal.rs` |

Se han reescrito las pruebas de la ventana antigua: una en `tests/finder.rs`, las
D-01 en `tests/compare.rs` y la de `:compare` en `tests/terminal.rs`.
