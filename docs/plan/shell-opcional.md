# Órdenes de shell desactivadas por defecto

Cambio anterior a la fase 7, en un commit propio. Criterios S de la sección 8.

## Tareas

1. [x] Especificación en las secciones 8 y 9.
2. [x] `[behavior] shell` y el punto de control en `core` (`State::may`).
3. [x] `%a` como datos en `input::macros`.
4. [x] Informe del importador, catálogos, manual y notas de la versión.

## Qué prueba cubre cada cosa

| Id | Prueba |
| --- | --- |
| S-01, S-02, S-04, S-06, S-08 | `tests/shell.rs` |
| S-03 | `tests/shell.rs`; al guardar el fichero, en `tests/terminal.rs` |
| S-05 | `tests/shell.rs`, y con nombres trampa y plantillas al azar en `tests/macros.rs` |
| S-07 | `tests/shell.rs` |
| S-09 | `tests/import.rs` |
