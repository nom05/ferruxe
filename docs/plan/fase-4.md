# Fase 4: Ir más allá

Criterio de salida: renombrado en bloque, archivos comprimidos y comparación de
directorios, con `fmt`, `clippy` y `test` limpios.

La especificación no da criterios con identificador para esta fase; son estos.

| Id | Criterio |
| --- | --- |
| B-01 | `cw` con varios ficheros, y `:rename`, abren el editor con un nombre por línea |
| B-02 | Intercambios y ciclos se resuelven sin pisar ningún fichero, y `u` los deshace |
| B-03 | Colisiones, nombres no válidos o líneas de más o de menos: no se toca nada |
| B-04 | Si falla un renombrado a medias, se deshacen los anteriores |
| B-05 | Los nombres que no son UTF-8 llegan intactos; los que llevan un salto de línea se rechazan |
| A-01 | `zip` y `tar` (también `gz`, `bz2`, `xz`, `zst`) se abren como carpetas; `h` sale |
| A-02 | Dentro no se puede borrar, mover, renombrar, crear ni pegar |
| A-03 | Copiar desde dentro extrae, con conflictos y `u` como cualquier copia |
| A-04 | Un archivo hostil (`..`, rutas absolutas, enlaces que salen) no escribe fuera del destino |
| A-05 | La vista previa enseña el contenido; abrir un fichero abre una copia de solo lectura |
| D-01 | `:compare` lista lo que solo está en un lado y lo que difiere por contenido |
| D-02 | `:compare!` además marca esas entradas en los dos paneles |
| D-03 | Se hace fuera del hilo de la interfaz y se puede cancelar |

## Tareas

1. [x] `ops`: `Request::RenameMany`, orden de los pasos y vuelta atrás.
2. [x] `core` y `app`: el editor, la comprobación de la lista y la pregunta de volver a editar.
3. [x] `fs::archive`: índice saneado, listado y lectura de un miembro.
4. [x] `ops`: extraer al copiar.
5. [x] `core`, `preview` y `app`: solo lectura, abrir copias y vista previa.
6. [x] Comparación de directorios.
7. [x] Documentación y medición de que no se han empeorado R-04 ni R-06.

## Qué prueba cubre cada cosa

El nombre de cada prueba empieza por el identificador.

| Id | Pruebas |
| --- | --- |
| B-01 a B-05 | `tests/rename.rs`; el editor de verdad, en `tests/terminal.rs` |
| A-01 a A-05 | `tests/archive.rs`; la copia temporal que se abre, en `tests/terminal.rs` |
| D-01 a D-03 | `tests/compare.rs`; el hilo de verdad, en `tests/terminal.rs` |

Sin probar: los miembros de `zip` cifrados, cancelar a mitad de una extracción
grande y un terminal real con tu editor y tus archivos.
