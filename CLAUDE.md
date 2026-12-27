# ferruxe

Gestor de ficheros TUI con la gramática de vifm. `docs/SPEC.md` manda.

## Comandos

- Compilar: `cargo build --release`
- Probar: `cargo test` · solo la gramática: `cargo test --test grammar`
- Aceptar capturas, después de mirarlas: `INSTA_UPDATE=always cargo test --test screens`
- Idiomas y manual: `cargo test --test i18n --test manual`. Capturas del README:
  `cargo test --test screens -- --ignored`
- Estilo: `cargo fmt --check` y `cargo clippy --all-targets -- -D warnings`
- Medir la interfaz: `scripts/bench-ui.py` (R-04, R-05 y R-06; medio minuto)
- Medir la copia: `scripts/bench.sh r01` (o `r02`, `r03`, `vifm`, `threads`), de una en una
- La prueba de macros es aleatoria: una pasada no basta tras tocar
  `input::macros`; repítela cientos de veces
- Empaquetar: `scripts/package.sh x86_64-unknown-linux-musl`; versiones y avisos:
  `cargo test --test release`. Al cambiar de versión, también `packaging/aur/PKGBUILD`
- Motor: `cargo test --test ops`; las que montan discos, con `-- --ignored`
- Con tuios, zellij y tmux de verdad: `cargo test --test multiplexers_real -- --ignored`

## Reglas

- Responde y documenta en español; código e identificadores, en inglés. El
  README principal va en inglés y el manual en español e inglés (sección 12).
- Desde la fase 5, ningún texto para el usuario va en el código: va en los
  cuatro catálogos de `locales/`. Lo que cambie para él, también en el manual.
- Trabaja por fases (`docs/plan/fase-N.md`) sin adelantar trabajo. Al acabar una,
  para, resume y espera el visto bueno.
- Primero la prueba y después el código. El identificador del criterio va en el
  nombre de la prueba (`g01_…`, `c03_…`).
- Lo ambiguo se resuelve como vifm, o como Vim, y se apunta en
  `docs/DECISIONS.md`. Si puede perder datos, pregunta.
- Comprueba en crates.io y docs.rs la versión y la API de cada dependencia.
- Las pruebas solo tocan directorios temporales; nunca ficheros ni papelera reales.
- Al ejecutar ferruxe para probarlo, a mano o desde un script, ponle siempre `confine`
  en un directorio de `/tmp` (`scripts/sandbox.sh` lo hace), salvo que se acuerde otra cosa.
- No des por cumplido lo que no hayas medido.
- `input` y `core` son puros. Nada toca el disco en el hilo de la interfaz.
- Todo texto ajeno pasa por `text::sanitize` antes de dibujarse.
