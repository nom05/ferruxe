# Claude al lado

## Qué es

`:claude` abre [Claude Code](https://code.claude.com/docs) en un recuadro dentro de
ferruxe, y desde ahí ve tu panel. Le pides «enséñame los vídeos de más de 1 GB que no toco desde enero», él los
busca y te los abre como una [lista](lists.md). Tú miras, quitas uno con `zd` y borras
tres con `3dd`.

**Claude mira y señala; tú actúas.** Sus herramientas de ferruxe no crean, cambian,
mueven, borran ni abren tus ficheros, ni leen lo que hay dentro.

Hace falta tener instalado Claude Code, con tu cuenta. ferruxe no lo incluye.

## Empezar

| Orden | Qué hace |
| --- | --- |
| `:claude` | Abre Claude Code en su recuadro. Si ya está abierto, lo enseña |
| `:claude curso` | Lo mismo, y te da un cursillo de ferruxe. También `:claude course` y `:claude cours` |
| `:claude on` | Solo escucha, para [conectar otro Claude Code](#conectar-un-claude-code-que-ya-tienes) |
| `:claude off` | Cierra el recuadro y a Claude Code, y deja de escuchar |

Sin una de estas órdenes no hay nada en marcha. Al salir de ferruxe se cierra también
Claude Code, sin preguntar: él guarda tus conversaciones. La próxima vez hay que volver a
pedirlo. Mientras está conectado, la barra de estado dice `Claude`. Con
[`:multiplexer`](multiplexer.md) la conversación sigue en el multiplexor.

Si sales de Claude Code con `/exit`, el recuadro desaparece. Si se cierra por un error, se
queda con lo último que dijo, y la primera tecla lo quita.

## Las teclas

Las teclas son de los ficheros o de Claude, y el marco activo dice de quién. Con el foco en
Claude, la barra de estado dice `CLAUDE` y todo lo que pulsas es para él, también `<esc>`,
`<tab>` y `<c-c>`. El borde de abajo del recuadro recuerda cómo salir.

| Desde los ficheros | Qué hace |
| --- | --- |
| `<a-c>` | Enseña el recuadro y entra en él, o lo esconde |
| `<c-w>l` | Al panel de la derecha y, si no hay más, a Claude |
| `<c-w>b` | A Claude, desde cualquier panel |
| `<c-w>f` | Lo pone fijo a la derecha o flotando |

| Desde Claude | Qué hace |
| --- | --- |
| `<a-c>` | Lo esconde y vuelve a los ficheros |
| `<c-w>h` | Al panel izquierdo; en la vista de tres columnas, a la lista |
| `<c-w>k` | Al panel de encima; en la vista de tres columnas, a la lista |
| `<c-w>w` | Al último panel en el que estabas |
| `<c-w>f` | Lo pone fijo o flotando, sin salir de él |
| `<c-w>.` | Le envía `Ctrl-w`, que borra una palabra |

- `<a-c>` se cambia con `toggle` en la [configuración](configuration.md#claude).
- `Mayús-Intro` y `Alt-Intro` añaden una línea, si tu terminal distingue la primera.
- `Ctrl-z` no se le envía: Claude Code se suspendería y el recuadro se quedaría parado.
- Lo que pegas llega como texto. Un salto de línea no lo envía.
- `/copy` copia en tu portapapeles, si las teclas son de Claude en ese momento.
- Si ferruxe pregunta algo mientras escribes en Claude, la última línea te avisa. Nada de lo
  que escribas allí lo contesta.

### Escondido

Claude sigue trabajando. Arriba, a la derecha, ferruxe dice cómo volver a verlo, si está
trabajando y, resaltado, `● Claude te espera` cuando ha acabado.

### Leer la conversación

Estas teclas son de Claude Code, y no de ferruxe. Si no las recuerdas, pregúntale a Claude.

| Teclas | Qué hacen |
| --- | --- |
| `RePág`, `AvPág` | Media pantalla |
| `Ctrl-Inicio`, `Ctrl-Fin` | Al principio, al último mensaje |
| `Ctrl-o` | Abre la conversación para leerla, con las teclas de abajo |

| Después de `Ctrl-o` | Qué hacen |
| --- | --- |
| `j`, `k` | Una línea |
| `Ctrl-d`, `Ctrl-u` | Media pantalla |
| `Ctrl-f`, `Ctrl-b` | Una pantalla |
| `g`, `G` | Al principio, al final |
| `{`, `}` | A lo anterior que dijiste, a lo siguiente |
| `/`, y después `n` y `N` | Busca, y va a la siguiente y a la anterior |
| `q`, `Esc` o `Ctrl-o` | Vuelve a donde se escribe |

- La rueda del ratón no llega a Claude: ferruxe no usa el ratón.
- Dentro de tuios o de tmux, `Ctrl-b` [se pulsa dos veces](multiplexer.md#lo-que-conviene-saber).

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
teclas y él mira si ha salido bien. Pregunta qué manejas y se salta lo que ya sepas. Con
Claude ya abierto, escríbele `/ferruxe:course`: él mismo te lo recuerda al empezar.

Se practica en una carpeta nueva, en `~/.local/state/ferruxe/claude/`, que ferruxe borra
al salir. Si has guardado en ella algo tuyo, la deja y te lo dice.

## Dónde se abre

En un recuadro de ferruxe, a la derecha de tus ficheros: debajo de la vista previa o, con dos
paneles, en la mitad de abajo del derecho. Si no hay sitio, o si tienes un solo panel, flota
encima de los ficheros, y al salir de él se esconde.

`<c-w>f` lo cambia hasta que cierres ferruxe. Para que sea siempre así:

```toml
[claude]
window = "float"
```

Con `open` lo abres en otra ventana, y entonces no hay recuadro. `%s` es lo que hay que
ejecutar:

```toml
[claude]
open = "foot %s"
```

### El modelo

Antes de abrir Claude Code, ferruxe te pregunta con qué modelo y con cuánto esfuerzo:

| Modelo | Para qué |
| --- | --- |
| Haiku | Rápido y ligero: dudas y búsquedas simples |
| Sonnet | Equilibrado: el cursillo y el día a día |
| Opus | Búsquedas y preguntas complicadas |
| El que ya uses | El modelo y el esfuerzo que tengas puestos en Claude Code |

`j` y `k` eligen el modelo, `h` y `l` el esfuerzo, `<cr>` abre y `<esc>` lo deja. Con más
esfuerzo piensa más, tarda más y gasta más. ferruxe recuerda lo último que elegiste, así que
casi siempre basta con `<cr>`. Vale solo para ese Claude Code: no cambia el que uses en otros
sitios.

Para que no pregunte, ponlo en la configuración. Ahí vale cualquier modelo de Claude Code:

```toml
[claude]
model = "sonnet"
effort = "medium"
```

## Qué puede hacer ese Claude Code

ferruxe lo abre sin sus herramientas de ejecutar órdenes y de leer o editar ficheros, y
sin tus otros servidores MCP. Lo abre en una carpeta vacía, para que no siga las
instrucciones que haya en la del panel. Ten en cuenta que:

- Tu `CLAUDE.md` personal, tus complementos y tus *hooks* siguen activos: son tuyos.
  ferruxe añade uno, que apunta qué conversación tienes para
  [pasar a un multiplexor](multiplexer.md) con ella.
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
