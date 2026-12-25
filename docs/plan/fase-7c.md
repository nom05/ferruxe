# Fase 7c: no salir de una carpeta

Va después de la 7b y antes de la 8. Criterios T-01 a T-14 de la sección 9.

Criterio de salida: pasan todas las T y las pruebas de antes, sin cambiar ninguna
captura, y `docs/BENCH.md` tiene T-14. Con `fmt`, `clippy` y `test` limpios.

## Tareas

1. [x] Especificación: apartado nuevo en la sección 9 y lo que contradecía.
2. [x] `src/confine.rs`: el límite y la única función que decide si algo está dentro.
3. [x] `[behavior] confine`: se lee, se valida y un valor incorrecto impide arrancar. T-11.
4. [x] Moverse: los hilos que listan comprueban la ruta real; `core` contesta al momento
   en los casos claros. T-02, T-03, T-04, T-06, T-10.
5. [x] Abrir, ver y editar pasan antes por un hilo que lo comprueba. T-05.
6. [x] Operar: comprobación única en el motor, antes de tocar nada. T-05, T-07, T-08, T-09.
7. [x] Listas y autocompletado. T-12.
8. [x] Prueba de propiedades. T-13.
9. [x] Catálogos, manual, `scripts/sandbox.sh`, decisiones y notas de la versión.
10. [x] Medir T-14.
11. [x] Después de probarla: el fichero de `--config` tiene que poder usarse, y el aviso
    del de siempre dice que se usan los valores de fábrica. F-01 a F-06.
12. [x] Ningún error del sistema ni de una biblioteca sale en inglés. L-08.

## Cómo

- `Limit` guarda la ruta escrita, para los avisos, y la real, para comparar.
- `core` solo rechaza por el texto lo que está justo encima de la ruta real del límite.
  Lo demás lo decide quien lee el disco, y su respuesta es la que vale.
- Cada efecto que lee o cambia algo lleva el límite que había al pedirlo.
- `Request::Confined` envuelve toda operación en `State::submit`, como `Checked` en las
  listas. El motor recorre la petición con un `match` exhaustivo.

## Qué prueba cubre cada cosa

| Id | Pruebas |
| --- | --- |
| T-01 | Todas las de antes. `git diff --stat tests/snapshots` sale vacío |
| T-02 | `tests/confine.rs`: `t02_*` |
| T-03 | `tests/confine.rs`: `t03_*` |
| T-04 | `tests/confine.rs`: `t04_*` |
| T-05 | `tests/confine.rs`: `t05_*` |
| T-06 | `tests/confine.rs`: `t06_*`; las rutas sueltas, en `src/confine.rs` |
| T-07 | `tests/confine.rs`: `t07_*`; toda variante de `Request`, en `src/ops/engine.rs` |
| T-08 | `tests/confine.rs`: `t08_*` |
| T-09 | `tests/confine.rs`: `t09_*` |
| T-10 | `tests/confine.rs`: `t10_*`; con el programa de verdad, en `tests/terminal.rs` |
| T-11 | `tests/confine.rs`: `t11_*`; al arrancar, sin `HOME` y al guardar, en `tests/terminal.rs` |
| T-12 | `tests/confine.rs`: `t12_*` |
| T-13 | `tests/confine.rs`: `t13_*`, de propiedades |
| T-14 | `scripts/bench-ui.py --confine`; resultados en `docs/BENCH.md` |
| F-01 a F-06 | `tests/terminal.rs`: `f01_*` a `f06_*`; los mensajes de TOML, en `src/config/syntax.rs` |
| L-08 | `src/ops/mod.rs` y `tests/archive.rs`: `l08_*`; `tests/i18n.rs`: `l04_*` |
