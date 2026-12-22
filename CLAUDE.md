# ferruxe

Gestor de ficheros TUI con la gramática de vifm. `docs/SPEC.md` manda.

## Comandos

- Compilar: `cargo build --release`
- Probar: `cargo test` · solo la gramática: `cargo test --test grammar`
- Aceptar capturas, después de mirarlas: `INSTA_UPDATE=always cargo test --test screens`
- Estilo: `cargo fmt --check` y `cargo clippy --all-targets -- -D warnings`
- Medir la interfaz: `scripts/bench-ui.py` (R-04 y R-06; unos 10 s)

## Reglas

- Responde y documenta en español; código e identificadores, en inglés.
- Trabaja por fases (`docs/plan/fase-N.md`) sin adelantar trabajo. Al acabar una,
  para, resume y espera el visto bueno.
- Primero la prueba y después el código. El identificador del criterio va en el
  nombre de la prueba (`g01_…`, `c03_…`).
- Lo ambiguo se resuelve como vifm, o como Vim, y se apunta en
  `docs/DECISIONS.md`. Si puede perder datos, pregunta.
- Comprueba en crates.io y docs.rs la versión y la API de cada dependencia.
- Las pruebas solo tocan directorios temporales; nunca ficheros ni papelera reales.
- No des por cumplido lo que no hayas medido.
- `input` y `core` son puros. Nada toca el disco en el hilo de la interfaz.
- Todo texto ajeno pasa por `text::sanitize` antes de dibujarse.
