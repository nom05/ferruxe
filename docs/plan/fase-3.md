# Fase 3: Sustituir a vifm

Criterio de salida: pasan I-01 a I-07 y las pruebas de seguridad de macros, y
`fmt`, `clippy` y `test` limpios.

## Tareas

1. [x] `input::macros`: `%c %C %f %F %d %D %a %m %u %i %%` y `:p :h :t :r :e`,
   sin que un nombre pueda convertirse en órdenes.
2. [x] `input::ex`: rangos, órdenes, abreviaturas y argumentos.
3. [x] `core`: modo línea de órdenes, historial, autocompletado, órdenes propias
   y de usuario, `:!`, `:!!`, `:! &`, `:trash empty` (con confirmación).
4. [ ] Buscador difuso (`/`), y `:search`, `n`, `N`.
5. [ ] Reglas `[[open]]` y `[[preview]]`, visores externos con límite, `gb`.
6. [ ] Imágenes en la preview (`ratatui-image`).
7. [ ] `import-vifmrc` con los criterios I, con las 10 marcas.
8. [ ] Documentación y medición de que no se ha empeorado R-04 ni R-06.

## Qué prueba cubre cada cosa

- Seguridad de las macros: `tests/macros.rs`, con nombres trampa y 4000
  plantillas aleatorias ejecutadas de verdad en un directorio temporal.
- Análisis de la línea de órdenes: `tests/ex.rs`.
- Órdenes, historial, autocompletado y `:trash empty`: `tests/cmdline.rs`,
  `tests/screens.rs` y `tests/terminal.rs`.
- Pendiente dentro de la línea de órdenes: `:file` llega con las reglas de
  apertura (tarea 5).
