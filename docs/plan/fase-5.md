# Fase 5: Darlo a conocer

Criterio de salida: pasan todas las L y las M de la sección 12, con `fmt`,
`clippy` y `test` limpios. Primero los idiomas y después el manual.

## Tareas

1. [x] `i18n`: `Text` (identificador y datos), catálogos de Fluent y elección de idioma. L-02.
2. [x] `ops`, `fs`, `preview`, `input` y `config` devuelven `Text`, no frases.
3. [x] `core` y `ui`: el idioma vive en el estado y se cambia al guardar la configuración.
4. [x] `app`, `cli` e `import`.
5. [x] Teclas de los diálogos según el idioma. L-03 y L-06.
6. [x] Catálogos `en`, `fr` y `gl`. L-01 y L-05.
7. [x] Prueba de que no quedan textos en `src/`. L-04.
8. [x] Medir R-04 y R-06. L-07.
9. [x] `LICENSE` y licencias de las dependencias. M-05.
10. [x] Manual en español y en inglés. M-01, M-02 y M-03.
11. [x] README en los cuatro idiomas e instalación desde un clon limpio. M-04.

## Cómo

- `Text` es un dato: se compara, se clona y viaja entre hilos. No implementa
  `Display`, para que el compilador señale cada sitio donde falta el idioma.
- Cada catálogo se analiza la primera vez que se usa: arrancar solo paga uno.
- Los datos de texto se sanean al formatear, dentro del catálogo.
- Las pruebas que ya había siguen en español.

## Qué prueba cubre cada cosa

El nombre de cada prueba empieza por el identificador.

| Id | Pruebas |
| --- | --- |
| L-01, L-02, L-05 | `tests/i18n.rs` |
| L-03, L-06 | `tests/i18n.rs`, en los cuatro idiomas; de las preguntas de sí o no se prueban todas las letras |
| L-04 | `tests/i18n.rs`; también comprueba que todo mensaje usado existe y que no sobra ninguno |
| L-07 | `docs/BENCH.md` |
| M-01, M-02, M-03 | `tests/manual.rs`; los ejemplos de la línea de órdenes también se ejecutan |
| M-04 | A mano: `cargo install --git` desde un repositorio recién creado con estos ficheros y, el 2026-12-23, desde `github.com/nom05/ferruxe` |
| M-05 | `tests/manual.rs`, con las licencias que declara cada dependencia |

El usuario ha revisado el galego (`locales/gl.ftl` y `README.gl.md`) y lo da por
bueno, sin cambios. Pendiente: que un hablante nativo revise el francés.
