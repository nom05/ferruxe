# Copiar, mover y renombrar

## Registros

`yy` y `dd` guardan ficheros en un registro, y `p` los pega en el directorio en
que estés. `p` copia lo copiado y mueve lo cortado. `P` mueve siempre.

Hay un registro por letra, además del habitual: `"ayy` guarda en `a` y `"ap` lo
pega. `:registers` enseña lo que contienen. Se conservan entre sesiones.

## El panel de operaciones

Las operaciones se hacen en segundo plano, así que puedes seguir trabajando. Las
que van al mismo disco esperan en cola. El panel de abajo enseña el progreso, y
`<c-w>j` entra en él:

| Teclas | Acción |
| --- | --- |
| `j`, `k` | Elegir una operación |
| `p` | Pausar o seguir |
| `dd` | Cancelar o, si ha acabado, quitarla de la lista |
| `J`, `K` | Bajarla o subirla en la cola |
| `<cr>` | Ver sus errores o resolver sus conflictos |
| `<esc>` | Volver a los ficheros |

El panel se oculta tres segundos después de acabar, salvo que haya errores.

## Qué garantiza una copia

- Un corte de luz no deja un fichero a medias con su nombre final: se escribe
  con un nombre temporal, `.ferruxe-…`, y se renombra al acabar.
- Al mover a otro disco, el original se borra solo cuando la copia está escrita
  en el disco.
- Si el original cambia mientras se copia, se avisa y no se borra.
- Se conservan permisos, fechas, atributos extendidos, ACL, enlaces y huecos de
  los ficheros dispersos. Lo que no se pueda conservar sale como aviso.
- Tras copiar a un disco extraíble, un aviso dice cuándo puedes desmontarlo.

En btrfs y XFS, copiar dentro del mismo disco es casi instantáneo: se comparten
los datos.

## Renombrar en la fila

`cw` edita el nombre en su sitio. `<cr>` lo acepta y `<esc>` lo cancela. Nunca se
pisa un fichero que ya exista.

## Renombrar en bloque

Con varios ficheros seleccionados o marcados, `cw` abre tu editor con un nombre
por línea. `cW` los enseña sin extensión. También vale `:rename`, y `:%rename`
los coge todos.

- Una línea vacía deja el nombre como estaba.
- Tiene que haber tantas líneas como ficheros.
- Se pueden intercambiar nombres.
- Si hay un fallo no se toca nada, y puedes volver a editar la lista.
- Salir del editor con error (`:cq` en Vim) cancela.
- `u` deshace todo el cambio de una vez.

## Crear y cambiar permisos

`<f7>` o `:mkdir` crean directorios, y `:touch`, ficheros vacíos. `:chmod 755` o
`:chmod u+x` cambian permisos. Los cambios de permisos no se deshacen con `u`.
