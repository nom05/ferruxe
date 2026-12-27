# Al lado y en un multiplexor

Un multiplexor reparte la terminal en paneles y sigue abierto aunque la cierres. ferruxe se
entiende con tres: **tuios, zellij y tmux**. Dentro de uno, abre el editor o un shell al
lado sin dejar los ficheros. Desde fuera, `:multiplexer` lo mete en uno con todo lo que
tienes.

## Las teclas

| Teclas | Dentro de un multiplexor | Fuera |
| --- | --- | --- |
| `o` | Los ficheros, en el nvim de al lado | En el editor, a pantalla completa |
| `O` | Los ficheros, en un editor nuevo en una pestaña | Igual que `o` |
| `,t` | Un shell al lado, en este directorio | `$TERMINAL` |
| `,T` | Un shell en una pestaña, en este directorio | Igual que `,t` |

- `o` y `O` abren los mismos ficheros que copiaría `yy`: `3o` abre tres, y con ficheros
  marcados o en Visual, esos. Los directorios se saltan. Dentro de un
  [comprimido](archives.md), solo el del cursor.
- Usan siempre tu editor, como `<f4>`, sin mirar las [reglas de apertura](configuration.md).
- «Pestaña» es la del multiplexor: una ventana en tmux y un espacio de trabajo en tuios.
- `,t` y `,T` necesitan [`shell = true`](command-line.md#órdenes-de-shell).
- Moverte entre paneles, cambiarles el tamaño y cerrarlos es cosa de las teclas de tu
  multiplexor.

## El nvim de al lado

Hay uno por cada ferruxe: el siguiente `o` abre los ficheros en ese mismo nvim y te lleva a
él. Si lo cierras, se abre otro. Si está esperando una respuesta tuya, ferruxe te lo dice y
no abre nada. Al salir de ferruxe sigue abierto, con tus cambios.

Con LunarVim (`lvim`) pasa lo mismo, y con cualquier otro programa que lance Neovim si lo
pones en la clave [`nvim`](configuration.md#el-editor). Con los demás editores, cada `o` abre
un panel nuevo.

## Pasar a un multiplexor

| Orden | Qué hace |
| --- | --- |
| `:multiplexer` | Pasa al primero que tengas de tuios, zellij y tmux |
| `:multiplexer tmux` | Pasa a ese |

Viajan las pestañas, los cursores, el historial, los registros, las listas, los filtros, lo
marcado y lo que se puede deshacer. No viaja lo que repite `.`.

- **Con operaciones en marcha no se pasa,** porque se cortarían. Espera a que acaben o
  cancélalas.
- **Con [Claude](claude.md) abierto,** se cierra y se abre otra vez con la misma
  conversación, también después de `/clear` o `/resume`. Lo que tuvieras a medio escribir se
  pierde. Si está trabajando, no se pasa. Con tus *hooks* apagados (`disableAllHooks`),
  vuelve la conversación con la que lo abriste.
- Si algo falla, ferruxe sigue como estaba y dice por qué.

## Soltarte y volver

Puedes soltarte con la tecla de tu multiplexor o perder la conexión: ferruxe sigue abierto,
también con una copia en marcha. Al llegar te dice cómo volver, y al soltarte lo deja
escrito en la terminal. El número cambia cada vez:

| Dentro de | Cómo te sueltas | Cómo vuelves |
| --- | --- | --- |
| tuios | Con su tecla, o `tuios detach-client` | `tuios attach ferruxe-4242 --terminal-mode` |
| zellij | `Ctrl-g`, `Ctrl-o` y `d` | `zellij attach ferruxe-4242` |
| tmux | `Ctrl-b` y `d` | `tmux attach -t ferruxe-4242` |

Si no recuerdas el nombre, lo dicen `tuios ls`, `zellij ls` y `tmux ls`.

Al salir de ferruxe se cierra su panel, y la sesión con él si no quedaba ningún otro. Si
queda un nvim o un shell, la sesión sigue.

## Por SSH

Si se corta la conexión, lo que esté copiando un ferruxe que no está en un multiplexor se
interrumpe. Cuando a una copia le queda más de un minuto, ferruxe te avisa una vez.
Cancélala, escribe `:multiplexer` y repítela.

Algunos sistemas cierran todos tus programas al terminar tu última sesión, y también el
multiplexor (`KillUserProcesses` de systemd). Se evita con esto, una sola vez:

```sh
loginctl enable-linger
```

## Lo que conviene saber

- **tuios y tmux se quedan con `Ctrl-b`:** para subir una página se pulsa dos veces. tuios
  se queda además con `Ctrl-p`.
- **zellij empieza bloqueado,** y todas las teclas son para ferruxe. `Ctrl-g` lo desbloquea.
- **[`confine`](configuration.md#no-salir-de-una-carpeta) no limita un multiplexor,** igual
  que no limita `:!`: ahí se puede abrir un shell en cualquier carpeta.
- **GNU screen no se admite:** dentro de él todo va como fuera.
- **Uno dentro de otro** funciona: cuenta el de dentro.
- Con `--choose-file` no se puede pasar a un multiplexor.
