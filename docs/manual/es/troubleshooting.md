# Solución de problemas

## Los iconos salen como cuadrados

Falta una fuente Nerd Font en la terminal. Instálala, o pon `icons = "ascii"` en
[`[ui]`](configuration.md#aspecto).

## El programa sale en otro idioma

Mira `echo $LC_ALL $LC_MESSAGES $LANG`, o fija el idioma con `language` en la
[configuración](configuration.md#aspecto). El francés está pendiente de revisión.

## Las imágenes se ven a cuadros

Son medios bloques: ferruxe no ha reconocido la terminal, o estás dentro de tmux o
screen. Prueba `images = "kitty"` o `images = "sixel"` y reinicia.

## Intro ya no abre los comprimidos con mi programa

Pon [`archives = false`](archives.md#abrirlos-con-otro-programa).

## Una macro se rechaza

El aviso dice por qué. Se explica en
[Nombres peligrosos](command-line.md#nombres-peligrosos).

## No me deja subir

El aviso dice «Fuera del límite» y cuál es. Lo pone `confine` en tu configuración:
`,c` la abre, aunque esté fuera. Cambia la carpeta o borra la línea, y guarda. Se explica
en [No salir de una carpeta](configuration.md#no-salir-de-una-carpeta).

## No arranca por `confine`

El valor no es la ruta absoluta de una carpeta que exista. ferruxe no se abre sin el
límite que has pedido: el mensaje da el fichero, la línea y el motivo. Copia ahí lo que
escriba `readlink -f` con tu carpeta, o borra la línea. También pasa si otro error del
fichero no deja leer `confine`: corrige antes ese error.

## No arranca con `--config`

El fichero que has indicado no existe, no se puede leer o tiene un error de sintaxis, y
ferruxe no se abre con otra configuración en su lugar. El mensaje da el fichero, el motivo
y, si es un error de sintaxis, la línea. Para empezar uno nuevo, créalo antes vacío.

## `<c-i>` cambia de panel

La terminal envía lo mismo para Ctrl-i y para el tabulador. Usa `:forward`.

## `yf` no llega al portapapeles

ferruxe usa `wl-copy`, `xclip` o `xsel`, y además pide a la terminal que lo copie,
para que funcione por SSH. Algunas terminales lo tienen desactivado (OSC 52).

## Ha quedado un fichero `.ferruxe-…`

Es de una copia que se cortó de golpe. Si no hay ninguna en marcha, puedes
borrarlo. Si se llama `.ferruxe-rename-…`, **no lo borres**: es un fichero tuyo a
medio renombrar, con su nombre al final. Renómbralo.

## Se ha perdido un aviso

`:messages` lista los de esta sesión.

## Informar de un fallo

En [GitHub](https://github.com/nom05/ferruxe/issues). Di qué teclas pulsaste, tu
terminal y lo que dice `ferruxe --version`. Quita antes los nombres de ficheros que
no quieras enseñar.
