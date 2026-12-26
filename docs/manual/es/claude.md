# Claude al lado

## Qué es

`:claude` abre [Claude Code](https://code.claude.com/docs) al lado de ferruxe, y desde
ahí ve tu panel. Le pides «enséñame los vídeos de más de 1 GB que no toco desde enero», él los
busca y te los abre como una [lista](lists.md). Tú miras, quitas uno con `zd` y borras
tres con `3dd`.

**Claude mira y señala; tú actúas.** Sus herramientas de ferruxe no crean, cambian,
mueven, borran ni abren tus ficheros, ni leen lo que hay dentro.

Hace falta tener instalado Claude Code, con tu cuenta. ferruxe no lo incluye.

## Empezar

| Orden | Qué hace |
| --- | --- |
| `:claude` | Abre Claude Code al lado |
| `:claude curso` | Lo mismo, y te da un cursillo de ferruxe. También `:claude course` |
| `:claude on` | Solo escucha, para [conectar otro Claude Code](#conectar-un-claude-code-que-ya-tienes) |
| `:claude off` | Desconecta a Claude y deja de escuchar |

Sin una de estas órdenes no hay nada en marcha. Al salir de ferruxe se acaba, y la
próxima vez hay que volver a pedirlo. Mientras está conectado, la barra de estado dice
`Claude`.

## Qué sale de tu máquina

La primera vez, ferruxe te pregunta. Los **nombres, tamaños y fechas** que Claude
consulte van a Anthropic, como lo que le escribes. El **contenido** de los ficheros, no.
Si dices que sí, no vuelve a preguntar.

Claude no ve lo que tecleas. La excepción es la carpeta de prácticas del cursillo, donde
ve tu última orden para saber si te ha salido, pero nunca lo que escribes en `:` o al
renombrar.

Con [`confine`](configuration.md#no-salir-de-una-carpeta), Claude tampoco sale de esa
carpeta.

## Que no te estorbe

- Claude solo mueve algo si llevas un segundo sin teclear y no tienes nada a medias.
- Después de un cambio suyo, ferruxe no hace caso a tus teclas durante medio segundo, y
  avisa. Así un `dd` no cae sobre otro fichero.
- `<c-o>` te devuelve a donde estabas.
- Si ya has marcado ficheros, Claude no marca otros.

## El cursillo

`:claude curso` te enseña ferruxe en ocho lecciones cortas: Claude explica, tú pulsas las
teclas y él mira si ha salido bien. Pregunta qué manejas y se salta lo que ya sepas.

Se practica en una carpeta nueva, en `~/.local/state/ferruxe/claude/`, que ferruxe borra
al salir. Si has guardado en ella algo tuyo, la deja y te lo dice.

## Dónde se abre

Lo primero que encuentre de esta lista:

1. Lo que diga `open` en la [configuración](configuration.md#claude).
2. Un panel de zellij, si estás dentro.
3. Un panel de tmux, si estás dentro.
4. Una región de GNU screen, si estás dentro.
5. Si no estás dentro de ninguno, ferruxe abre el primero que tengas instalado, por ese
   mismo orden, y sigue dentro de él.
6. Si no tienes ninguno, una ventana de la terminal que diga `$TERMINAL`.
7. Si no hay nada de eso, te enseña una orden, ya copiada, para otra terminal.

Si usas uno dentro de otro, o quieres que se abra uno en concreto, elige con `multiplexer`:

```toml
[claude]
multiplexer = "tmux"
```

Con `open` lo abres donde quieras. `%s` es lo que hay que ejecutar:

```toml
[claude]
open = "foot %s"
```

Cuando ferruxe se pasa a un multiplexor, la ventana parpadea y sigues donde estabas, con
tus pestañas, listas, filtros y ficheros marcados, y `u` deshace lo de antes. Ten en cuenta
que:

- Al salir de ferruxe se cierra también ese multiplexor, y Claude Code con él.
- Si hay operaciones en marcha, ferruxe te pide que esperes a que acaben.
- Las imágenes de la vista previa pueden verse peor que fuera.
- Un zellij abierto así empieza con sus teclas bloqueadas: pulsa `Ctrl-g` para usarlas.
- Si prefieres una ventana aparte, ponla en `open`.

En screen, al cerrar Claude Code queda la región vacía: `Ctrl-a X` la quita.

### El modelo

Se usa el que tengas en Claude Code. Para que aquí sea otro, sin cambiar el tuyo:

```toml
[claude]
model = "sonnet"
```

### Las teclas de zellij

zellij se queda con algunas teclas antes de que lleguen a ferruxe. Con las suyas de
fábrica, **`<c-q>` cierra zellij entero**, y `<c-o>`, `<a-i>`, `<a-o>`, `<c-n>`, `<c-p>` y
`<c-h>` tampoco llegan. Pulsa `Ctrl-g` para que zellij las deje pasar todas, y otra vez
`Ctrl-g` cuando quieras usar las suyas, por ejemplo para cambiar de panel.

## Qué puede hacer ese Claude Code

ferruxe lo abre sin sus herramientas de ejecutar órdenes y de leer o editar ficheros, y
sin tus otros servidores MCP. Lo abre en una carpeta vacía, para que no siga las
instrucciones que haya en la del panel. Ten en cuenta que:

- Tu `CLAUDE.md` personal, tus complementos y tus *hooks* siguen activos: son tuyos.
- **Una línea que empieza por `!` en Claude Code ejecuta una orden de shell.** La
  escribes tú, no Claude, pero `shell = false` no la impide: solo vale dentro de ferruxe.

## Conectar un Claude Code que ya tienes

Una sola vez:

```sh
claude mcp add ferruxe -- ferruxe mcp
```

Después, `:claude on` en ferruxe y abre Claude Code donde quieras. **Ese Claude conserva
todas sus herramientas**: con ellas puede leer, cambiar y borrar ficheros, según los
permisos que le des. Lo que se dice en esta página vale solo para las de ferruxe.

Si hay varios ferruxe escuchando, el error los enumera, y se elige uno con
`ferruxe mcp --socket`. Solo se conecta un Claude a la vez a cada uno.
