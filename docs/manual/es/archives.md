# Archivos comprimidos

## Entrar y extraer

`l` o `<cr>` entran en un archivo comprimido como si fuera una carpeta. Para
extraer, coge lo que quieras con `yy` y pégalo fuera con `p`, o usa `<f5>` hacia
el otro panel. Para extraerlo todo, entra y pulsa `ggyG`.

Se admiten `zip` (también `jar`, `war` y `ear`) y `tar`, solo o comprimido con
gzip, bzip2, xz o zstd.

## Solo lectura

Dentro de un archivo no se puede mover, borrar, renombrar ni crear. Abrir un
fichero abre una copia temporal: **lo que cambies en ella no vuelve al archivo**.

## Seguridad

No se enseñan los miembros con rutas absolutas o con `..`, ni dispositivos. Los
enlaces solo se siguen dentro del archivo, y al extraer se quitan los permisos
especiales (setuid, setgid y sticky).

## Límites

- `7z`, `rar` e `iso` no se admiten.
- Los `zip` cifrados, o comprimidos con algo distinto de deflate, se listan pero
  no se extraen.
- Un archivo puede tener hasta 500 000 miembros.

## Abrirlos con otro programa

Las [reglas `[[open]]`](configuration.md#reglas-de-apertura) siguen en `:file`.
Para que `<cr>` las use y no entre en el archivo:

```toml
[behavior]
archives = false
```
