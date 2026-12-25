# Fase 6: Repartirlo

Criterio de salida: pasan todas las P de la sección 13 menos P-04 (aplazada), con `fmt`, `clippy` y
`test` limpios.

## Tareas

1. [x] Avisos de licencias: `examples/notices.rs`. P-02.
2. [x] `scripts/package.sh`: binario estático y `.tar.gz`. P-03.
3. [x] `.github/workflows/release.yml`. P-05.
4. [x] `packaging/aur/PKGBUILD`. P-01 y P-04.
5. [x] Medir el binario estático. P-06.
6. [x] Instalación en los README y el manual.
7. [x] Pasar `actionlint`; sus dos avisos, sobre comodines, están corregidos.
8. [x] Ensayo del workflow en GitHub, con ARM64.
9. [x] Etiqueta y release `v0.1.0`, publicada por el usuario el 2026-12-23.

Aplazado (2026-12-23): el AUR no deja crear cuentas por ahora. Cuando se pueda,
`namcap`, `pkgctl build`, subir el paquete y añadirlo a los README y al manual.

## Qué prueba cubre cada cosa

| Id | Estado |
| --- | --- |
| P-01, P-02 | `tests/release.rs` |
| P-03 | `scripts/package.sh` lo comprueba al empaquetar. Hecho en las dos arquitecturas, en GitHub |
| P-04 | A mano, el 2026-12-23: `makepkg` compila y pasa las pruebas en esta máquina, con un tarball local. Falta `namcap` y un entorno limpio (`pkgctl build`) |
| P-05 | Un paso del workflow, antes de compilar. Su `grep`, probado a mano: acepta `v0.1.0` y rechaza `v0.2.0` y `v0.1.0-rc1`. En GitHub ha aceptado `v0.1.0`; el rechazo no se ha probado allí |
| P-06 | `docs/BENCH.md` |

## Publicar una versión

1. Poner la versión en `Cargo.toml` y en `packaging/aur/PKGBUILD` (`pkgrel=1`),
   y `cargo test --test release`, que también actualiza `Cargo.lock`.
2. Commit y push. En GitHub, Actions → release → Run workflow: compila sin publicar.
3. `git tag v0.1.0 && git push origin v0.1.0`. Al acabar, revisar y publicar el
   borrador de la release, con lo de `docs/RELEASE-NOTES.md` arriba.
4. Con el AUR abierto, en `packaging/aur`: `updpkgsums`, `namcap PKGBUILD` y `pkgctl build`.
5. En el clon de `ssh://aur@aur.archlinux.org/ferruxe.git`: copiar el `PKGBUILD`,
   `makepkg --printsrcinfo > .SRCINFO`, commit de los dos y push a `master`. El
   correo de los commits se ve: usar el de `users.noreply.github.com`.
