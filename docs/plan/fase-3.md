# Fase 3: Sustituir a vifm

Criterio de salida: pasan I-01 a I-07 y las pruebas de seguridad de macros, y
`fmt`, `clippy` y `test` limpios.

## Tareas

1. [x] `input::macros`: `%c %C %f %F %d %D %a %m %u %i %%` y `:p :h :t :r :e`,
   sin que un nombre pueda convertirse en órdenes.
2. [x] `input::ex`: rangos, órdenes, abreviaturas y argumentos.
3. [x] `core`: modo línea de órdenes, historial, autocompletado, órdenes propias
   y de usuario, `:!`, `:!!`, `:! &`, `:trash empty` (con confirmación).
4. [x] Buscador difuso (`/`), y `:search`, `n`, `N`.
5. [x] Reglas `[[open]]` y `[[preview]]`, visores externos con límite, `gb`.
6. [x] Imágenes en la preview (`ratatui-image`).
7. [x] `import-vifmrc` con los criterios I, con las 10 marcas.
8. [x] Documentación y medición de que no se ha empeorado R-04 ni R-06.

## Qué prueba cubre cada cosa

- Seguridad de las macros: `tests/macros.rs`, con nombres trampa y 4000
  plantillas aleatorias ejecutadas de verdad en un directorio temporal.
- Análisis de la línea de órdenes: `tests/ex.rs`.
- Órdenes, historial, autocompletado y `:trash empty`: `tests/cmdline.rs`,
  `tests/screens.rs` y `tests/terminal.rs`.
- Buscador difuso y `/`: `tests/finder.rs` (recorrido, `smartcase`, teclas y
  pantalla) y `tests/terminal.rs` (hilos y `Ctrl-h` en un terminal real).
  `:search`, `n` y `N`: `tests/cmdline.rs`. Medido con 202 040 entradas en
  `/tmp`: primeros resultados a los 2,5 ms, árbol entero a los 164 ms y cada
  consulta entre 7 y 31 ms.
- Reglas `[[open]]` y `[[preview]]`, `gb` y `:file`: `tests/open.rs` (patrones,
  MIME, programas que faltan, macros, visores con límite de tiempo y de salida,
  cancelación) y `tests/terminal.rs`.
- Imágenes: `tests/images.rs` y `tests/terminal.rs` (la secuencia gráfica llega al
  terminal). **No comprobado a la vista** en ningún terminal.
- Importador: `tests/import.rs`.

| Criterio | Prueba |
| --- | --- |
| I-01 marcas (las 10) | `i01_every_mark_is_imported` |
| I-02 órdenes de usuario | `i02_each_user_command_is_imported_or_reported` |
| I-03 `FZFfind` y `/` | `i03_fzffind_and_the_slash_are_the_finder_of_ferruxe` |
| I-04 atajos de fábrica | `i04_bindings_like_the_factory_ones_are_not_repeated` |
| I-05 programas sin instalar | `i05_…` en `tests/import.rs` y `tests/open.rs` |
| I-06 el TOML se carga | `i06_the_result_loads_and_carries_the_settings` |
| I-07 ningún proceso | `i07_no_process_is_started` |
