# Listas

## Qué son

Una lista es un panel con ficheros de carpetas distintas. Todo lo que haces en un
directorio sirve en ella: `3dd`, `yy`, `cw`, `t`, `.`, `u` o `=`. Por ejemplo,
`/`, escribir `.log`, `<c-q>` y `5dd` manda a la papelera cinco registros de cinco
carpetas, y `u` los devuelve a su sitio.

## De dónde salen

| Origen | Qué contiene |
| --- | --- |
| `<c-q>` en el [buscador](finder.md) | Los resultados, los mejores primero |
| [`%u`](command-line.md#macros) | Los ficheros que escribe una orden, uno por línea |
| [`:compare`](compare.md) | En cada panel, lo suyo que sobra o difiere |

El título dice qué es, cuántos ficheros tiene y desde qué directorio se hizo. Cada
fila enseña la ruta desde ese directorio, o la completa si está fuera. También
salen los ocultos.

## Moverse

| Teclas | Acción |
| --- | --- |
| `gf` | Ir al directorio del fichero |
| `h`, `gh` | Salir al directorio desde el que se hizo la lista |
| `<c-o>` | Volver a la lista, con su orden, filtro, marcas y cursor |
| `zd` | Quitar de la lista sin tocar el fichero. `3zd` quita tres |

`=`, `:search` y `:select` miran la ruta que se ve; `f` y `F`, solo el nombre. `S`
añade «orden original». Las listas se olvidan al salir de ferruxe.

## Operar

- **Un directorio y algo de dentro:** si eliges los dos, se actúa una vez, sobre el
  directorio.
- **Nombres repetidos:** al llevar a un directorio dos ficheros que se llaman
  igual, se pregunta antes de empezar. Si aceptas, el segundo se llama
  `informe (2).pdf`.
- **Pegar:** una lista no es un directorio, así que en ella no funcionan `p`,
  `<f7>` ni `:mkdir`, ni se puede copiar o mover hacia ella.
- **Renombrar varios:** el editor enseña las rutas, pero solo se puede cambiar el
  nombre.
- **Órdenes:** `%d` es el directorio desde el que se hizo la lista, y `%f` da las
  rutas desde él.

## Si algo cambia por fuera

La lista enseña lo que existe: lo que cortas desaparece y vuelve con `u`. Si otro
programa borra un fichero de los que se ven, su fila desaparece sola. Si le cambia
el nombre sin sacarlo de su directorio, la fila cambia con él y conserva su sitio,
su marca y el cursor. Si lo lleva a otro directorio, la fila desaparece. Y si falta
alguno de los que has elegido, no se toca ninguno y se avisa.
