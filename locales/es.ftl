### Español

## ops

error-no-space = no queda espacio en el disco
error-quota = se ha agotado la cuota de disco
error-access = permiso denegado
error-not-permitted = operación no permitida
error-not-found = no existe
error-not-text = no es texto UTF-8
error-loop = enlaces simbólicos en círculo
error-bad-data = su contenido no es válido o está incompleto
error-unknown = error desconocido
error-system = error { $n } del sistema
error-damaged-fs = el sistema de ficheros está dañado
error-running = es un programa que está en marcha
error-bad-name = el sistema de ficheros no admite ese nombre
error-too-many-links = tiene demasiados enlaces
error-too-many-arguments = son demasiados ficheros para una sola orden
error-no-exec = el sistema no sabe ejecutarlo
error-no-memory = falta memoria
error-try-again = el sistema está ocupado: vuelve a intentarlo
error-interrupted = interrumpido
error-pipe = el otro programa ha dejado de leer
error-no-device = el dispositivo no está disponible
error-no-key = está cifrado y falta la clave
error-network = el disco de red no responde
error-exists = ya existe
error-read-only = el sistema de ficheros es de solo lectura
error-io = error de lectura o escritura del disco
error-not-empty = el directorio no está vacío
error-busy = está en uso
error-name-too-long = el nombre es demasiado largo
error-not-dir = no es un directorio
error-is-dir = es un directorio
error-too-big = demasiado grande para ese sistema de ficheros
error-other-fs = está en otro sistema de ficheros
error-too-many-open = demasiados ficheros abiertos
error-unsupported = el sistema de ficheros no lo admite
error-internal = error interno
error-at = { $path }: { $why }
ops-nothing-touched = { $why }: no se ha tocado nada
ops-not-regular = ya no es un fichero normal
ops-socket = los sockets no se copian
ops-unknown-type = tipo de fichero desconocido
ops-inside-itself = no se puede poner dentro de sí mismo
ops-holds-source = contiene el original: no se sobrescribe
ops-cannot-trash-old = no se puede guardar en la papelera lo que había: { $why }
ops-not-synced = no se pudo asegurar en el disco: se conserva el original
ops-changed-kept = cambió durante la copia: se conserva el original
ops-changed = cambió durante la copia
ops-incomplete-kept = no se ha copiado entero: se conserva el original
ops-undeletable-kept = no tienes permiso para borrarlo: se conserva el original entero
ops-changed-partly-kept = cambió durante la copia: se conserva lo que no se ha copiado
ops-already-in-trash = ya está en la papelera: D lo borra para siempre
ops-renamed-partly = renombrado solo en parte: u vuelve atrás
ops-undone-partly = deshecho solo en parte
ops-cancelled = cancelado
ops-not-moved = no se pudo mover
ops-gone = { $path } ya no está
ops-has-changed = { $path } ha cambiado
ops-exists-again = { $path } vuelve a existir
ops-listed-twice = está dos veces en la lista
ops-same-target = es el destino de dos ficheros
ops-archive-read-only = un archivo comprimido es de solo lectura: se copia, no se mueve
ops-lost-xattrs =
    { $n ->
        [one] no se conserva los atributos extendidos en { $n } fichero
       *[other] no se conserva los atributos extendidos en { $n } ficheros
    }
ops-lost-acl =
    { $n ->
        [one] no se conserva la lista de acceso (ACL) en { $n } fichero
       *[other] no se conserva la lista de acceso (ACL) en { $n } ficheros
    }
ops-lost-owner =
    { $n ->
        [one] no se conserva el propietario en { $n } fichero
       *[other] no se conserva el propietario en { $n } ficheros
    }
ops-lost-mode =
    { $n ->
        [one] no se conserva los permisos en { $n } fichero
       *[other] no se conserva los permisos en { $n } ficheros
    }
ops-lost-date =
    { $n ->
        [one] no se conserva la fecha en { $n } fichero
       *[other] no se conserva la fecha en { $n } ficheros
    }

## jobs

job-copy =
    { $n ->
        [one] Copiar { $n } fichero a { $place }
       *[other] Copiar { $n } ficheros a { $place }
    }
    .doing = Copiando
    .rest =
        { $n ->
            [one] { $n } fichero a { $place }
           *[other] { $n } ficheros a { $place }
        }
job-move =
    { $n ->
        [one] Mover { $n } fichero a { $place }
       *[other] Mover { $n } ficheros a { $place }
    }
    .doing = Moviendo
    .rest =
        { $n ->
            [one] { $n } fichero a { $place }
           *[other] { $n } ficheros a { $place }
        }
job-trash =
    { $n ->
        [one] Enviar { $n } fichero a la papelera
       *[other] Enviar { $n } ficheros a la papelera
    }
    .doing = Enviando
    .rest =
        { $n ->
            [one] { $n } fichero a la papelera
           *[other] { $n } ficheros a la papelera
        }
job-delete =
    { $n ->
        [one] Borrar { $n } fichero para siempre
       *[other] Borrar { $n } ficheros para siempre
    }
    .doing = Borrando
    .rest =
        { $n ->
            [one] { $n } fichero para siempre
           *[other] { $n } ficheros para siempre
        }
job-link =
    { $n ->
        [one] Enlazar { $n } fichero en { $place }
       *[other] Enlazar { $n } ficheros en { $place }
    }
job-rename = Renombrar { $path }
job-rename-to = Renombrar { $path } a { $name }
job-rename-many =
    { $n ->
        [one] Renombrar { $n } fichero en { $place }
       *[other] Renombrar { $n } ficheros en { $place }
    }
job-create = Crear { $path }
job-create-many =
    { $n ->
        [one] Crear { $n } elemento
       *[other] Crear { $n } elementos
    }
job-chmod =
    { $n ->
        [one] Permisos de { $n } fichero cambiados
       *[other] Permisos de { $n } ficheros cambiados
    }
job-empty-trash = Vaciar la papelera
done-copy =
    { $n ->
        [one] { $n } fichero copiado
       *[other] { $n } ficheros copiados
    }
done-move =
    { $n ->
        [one] { $n } fichero movido
       *[other] { $n } ficheros movidos
    }
done-link =
    { $n ->
        [one] { $n } fichero enlazado
       *[other] { $n } ficheros enlazados
    }
done-rename =
    { $n ->
        [one] { $n } fichero renombrado
       *[other] { $n } ficheros renombrados
    }
done-trash =
    { $n ->
        [one] { $n } fichero a la papelera
       *[other] { $n } ficheros a la papelera
    }
done-delete =
    { $n ->
        [one] { $n } fichero para siempre
       *[other] { $n } ficheros para siempre
    }
done-and-skipped = { $what }, { $n } sin tocar
done-only-skipped =
    { $n ->
        [one] { $n } fichero sin tocar
       *[other] { $n } ficheros sin tocar
    }
done-cut = { $what } · p pega, u deshace
done-undoable = { $what } · u deshace
done-undone = deshecho: { $what }
done-redone = rehecho: { $what }
done-cancelled = cancelado: { $what }
more-errors =
    { $n ->
        [one] { $what } (y { $n } error más)
       *[other] { $what } (y { $n } errores más)
    }
more-warnings =
    { $n ->
        [one] { $what } (y { $n } aviso más)
       *[other] { $what } (y { $n } avisos más)
    }
synced = { $path }: todo escrito en el disco, ya se puede desmontar
sync-failed = { $path }: no se ha podido escribir todo: { $why }
no-trash-there =
    { $n ->
        [one] ahí no hay papelera: { $n } fichero sin borrar · D borra para siempre
       *[other] ahí no hay papelera: { $n } ficheros sin borrar · D borra para siempre
    }

## questions

ask-delete-one = ¿Borrar «{ $name }» para siempre? No se puede deshacer
ask-delete-many =
    { $n ->
        [one] ¿Borrar { $n } fichero para siempre? No se puede deshacer
       *[other] ¿Borrar { $n } ficheros para siempre? No se puede deshacer
    }
ask-empty-trash = ¿Vaciar la papelera? Todo lo que hay en { $path } y en la de este disco se borra para siempre. No se puede deshacer
ask-empty-trash-inside = ¿Vaciar las papeleras que están dentro de { $limit }? Todo lo que hay en ellas se borra para siempre. Las de fuera no se tocan. No se puede deshacer
ask-same-names = Hay { $n } ficheros con el nombre repetido, como «{ $name }». ¿Numerarlos?
ask-edit-again = { $why }. ¿Volver a editar la lista?
ask-quit =
    { $n ->
        [one] Hay una operación en marcha. ¿Cancelar y salir?
       *[other] Hay { $n } operaciones en marcha. ¿Cancelar y salir?
    }
confirm = Confirmar
confirm-yes = { $key } sí · otra tecla, no
    .key = s
choice-overwrite = sobrescribir
    .key = s
choice-skip = saltar
    .key = t
choice-rename = renombrar
    .key = r
choice-newest = más reciente
    .key = m
choice-merge = fusionar
    .key = f
choice-compare = comparar
    .key = c

## notices

nothing-done = no se ha hecho nada
name-empty = el nombre está vacío
name-reserved = ese nombre está reservado
name-slash = un nombre no puede llevar «/»
name-nul = un nombre no puede llevar un byte nulo
marked-hidden = hay marcados que el filtro oculta: Esc los desmarca
no-file = no hay ningún fichero
yanked =
    { $n ->
        [one] { $n } fichero al registro · p copia, P mueve
       *[other] { $n } ficheros al registro · p copia, P mueve
    }
still-cutting = todavía se está cortando: espera a que acabe
nothing-to-put = no hay nada que pegar
register-empty = el registro { $name } está vacío
no-link-to-trash = está en la papelera: no se enlaza
already-there = ya está en ese directorio
nothing-to-repeat = no hay ninguna operación que repetir
clipboard-path = al portapapeles: { $path }
clipboard-paths =
    { $n ->
        [one] { $n } ruta al portapapeles
       *[other] { $n } rutas al portapapeles
    }
undo-busy = hay una operación en marcha: espera o cancélala con Ctrl-w j
nothing-to-redo = no hay nada que rehacer
nothing-to-undo = no hay nada que deshacer
conflicts-waiting = hay conflictos por resolver: Ctrl-w j y Enter
no-jobs = no hay operaciones en marcha
only-queued-move = solo se reordena lo que está en cola
no-errors = sin errores ni conflictos
conflict-left = conflicto sin resolver: Ctrl-w j y Enter para volver
choice-refused = esa opción no vale para este conflicto
bulk-missing = faltan líneas: hay { $have } y deben ser { $want }
bulk-extra = sobran líneas: hay { $have } y deben ser { $want }
bulk-return = «{ $name }»: lleva un retorno de carro
bulk-bad-name = «{ $name }»: { $why }
bulk-repeated = «{ $name }» está repetido
bulk-exists = «{ $name }» ya existe
bulk-other-dir = «{ $name }»: aquí solo se cambia el nombre, no el directorio
bulk-newline = «{ $name }» lleva un salto de línea: renómbralo aparte con cw
bulk-nested = hay elegido un directorio y algo de dentro: renómbralos por separado
bulk-cancelled = renombrado cancelado: no se ha tocado nada
bulk-nothing = nada que renombrar
compare-in-archive = no se compara lo que está dentro de un archivo comprimido
compare-same = los dos paneles están en el mismo directorio
compare-in-list = para comparar, sal antes de la lista con gh
compare-cancelled = comparación cancelada
compare-failed = comparar: { $why }
compare-equal = los dos directorios son iguales
compare-done = { $here } en este panel y { $there } en el otro
compare-marked =
    { $n ->
        [one] { $n } diferencia marcada
       *[other] { $n } diferencias marcadas
    }
compare-marked-cut = { $n } diferencias marcadas: hay más
editor-needs-terminal = el editor necesita la terminal: ábrelo con Intro
not-a-command = «{ $text }» no es una orden
mark-set = marca { $name } puesta
no-last-find = no hay ningún f ni F que repetir
mark-missing = la marca { $name } no existe
mark-elsewhere = la marca { $name } está en otro directorio
mark-not-listed = la marca { $name } no está en la lista
mark-file-gone = el fichero de la marca { $name } no está
no-name-starts = ningún nombre empieza por «{ $c }» en ese sentido
link-broken = el enlace está roto
not-openable = no es un fichero normal: no se abre
not-regular = no es un fichero normal
no-more-history = no hay más historial
outside-limit = Fuera del límite, { $limit }. Lo pone confine en la configuración (,c)
outside-limit-file = { $why }. No se ha tocado nada: { $path }
outside-limit-moved = El panel pasa al límite, { $limit }: estaba fuera. Lo pone confine en la configuración (,c)
trash-outside = No hay ninguna papelera dentro del límite, { $limit }: no se ha vaciado nada. Lo pone confine en la configuración (,c)
no-finder-in-archive = el buscador no entra en los archivos comprimidos
open-inside-with-enter = dentro de un archivo comprimido, ábrelo con Intro
measuring = calculando el tamaño de { $path }…
wrap-on = ajuste de línea activado
wrap-off = ajuste de línea desactivado
no-last-selection = no hay ninguna selección anterior
read-only-copy = copia de solo lectura: lo que cambies no vuelve al archivo
config-reloaded = configuración recargada
and-more = { $what } (y { $n } más)
file-gone = el fichero ya no está
archives-read-only = los archivos comprimidos son de solo lectura
archives-no-commands = los archivos comprimidos son de solo lectura: sin órdenes dentro
prompt-mkdir = crear directorio:
prompt-find = buscar:
bad-regex = «{ $text }» no es una expresión regular
command-loops = «{ $name }» se llama a sí misma sin fin
command-gone = «{ $name }» ya no existe
mark-not-here = la marca { $name } no está aquí
list-empty = { $title }: no hay nada
list-find = buscar «{ $text }»
list-compare = diferencias con { $path }
list-count =
    { $n ->
        [one] { $n } fichero
       *[other] { $n } ficheros
    }
list-count-of = { $n } de { $total }
list-count-unfinished = { $n } de { $total }, sin terminar
list-count-cut = { $n }, recortada
list-no-files = { $what }: ningún fichero en la salida
list-not-files =
    { $n ->
        [one] { $n } línea de la salida no lleva a ningún fichero
       *[other] { $n } líneas de la salida no llevan a ningún fichero
    }
list-outside =
    { $n ->
        [one] { $n } fichero descartado: está fuera del límite, { $limit }. Lo pone confine en la configuración (,c)
       *[other] { $n } ficheros descartados: están fuera del límite, { $limit }. Lo pone confine en la configuración (,c)
    }
list-outside-too = { $what }. Además, { $also }
list-only = eso solo sirve en una lista
list-shows-hidden = una lista enseña siempre los ocultos
list-not-a-dir = una lista no es un directorio: no se puede poner nada en ella
list-dropped =
    { $n ->
        [one] { $n } fichero fuera de la lista, sin tocarlo
       *[other] { $n } ficheros fuera de la lista, sin tocarlos
    }
list-missing =
    { $n ->
        [one] ya no existe { $path }: no se ha tocado nada
       *[other] ya no existen { $n }, como { $path }: no se ha tocado nada
    }
no-previous-dir = no hay directorio anterior
needs-name = «{ $name }» necesita un nombre
one-target = «{ $name }» admite un solo destino
register-letter = el registro es una letra
rename-many-editor = para varios, «rename» sin nombre abre el editor
rename-bad = «rename» necesita un nombre, sin «/»
usage-chmod = uso: chmod 755, o chmod u+x,go-w
bad-mode = «{ $text }» no son permisos
bad-sort = no se ordena por «{ $text }»
bad-focus = «focus { $text }»: usa other, left o right
usage-mark = uso: mark letra [directorio [fichero]]
list-marks = Marcas
list-registers = Registros
list-messages = Mensajes
list-undo = Se puede deshacer
list-commands = Órdenes
compare-no-args = «compare» compara los dos paneles: no lleva argumentos
trash-unknown = «trash { $text }» no existe: usa trash empty
empty-no-args = «empty» no lleva argumentos
does-nothing-yet = «{ $name }» todavía no hace nada
busy-wait = hay una operación en marcha: espera a que acabe
needs-number = «{ $name }» necesita un número
unknown-option = no se conoce la opción «{ $name }»
no-search = no hay nada que repetir: usa :search
search-not-found = «{ $text }» no está
output-late = la salida de «{ $title }» llega tarde: se descarta

## commands

cmd-cd = cambiar de directorio
cmd-multiplexer = pasar a tuios, zellij o tmux
cmd-claude = que Claude vea el panel, al lado
cmd-pwd = mostrar el directorio
cmd-mkdir = crear directorios
cmd-touch = crear ficheros vacíos
cmd-copy = copiar a otro sitio
cmd-compare = comparar con el otro panel
cmd-move = mover a otro sitio
cmd-delete = a la papelera
cmd-rename = renombrar
cmd-chmod = cambiar permisos
cmd-sort = ordenar la lista
cmd-filter = filtrar la lista
cmd-search = buscar en la lista
cmd-select = seleccionar
cmd-unselect = quitar la selección
cmd-sync = llevar el otro panel
cmd-focus = cambiar de panel
cmd-mark = poner una marca
cmd-marks = ver las marcas
cmd-registers = ver los registros
cmd-tabnew = pestaña nueva
cmd-tabclose = cerrar la pestaña
cmd-view = preview en el otro panel
cmd-shell = abrir un shell
cmd-edit = editar
cmd-file = abrir con un programa
cmd-trash = ver o vaciar la papelera
cmd-empty = vaciar la papelera
cmd-jobs = panel de operaciones
cmd-undolist = ver lo que se puede deshacer
cmd-messages = ver los mensajes
cmd-back = atrás en el historial
cmd-forward = adelante en el historial
cmd-set = cambiar una opción
cmd-help = ayuda
cmd-reload = releer la configuración
cmd-q = cerrar la pestaña o salir
cmd-qa = salir
cmd-wq = guardar y salir
cmd-x = guardar y salir

## keys

key-down = bajar
key-up = subir
key-first-n = principio o posición n
key-first = principio
key-last-n = final o posición n
key-last = final
key-half-down = media página abajo
key-page-down = página abajo
key-page-up = página arriba
key-find-next = siguiente que empieza por…
key-find-previous = anterior que empieza por…
key-find-again = repetir f/F
key-find-reverse = repetir f/F al revés
key-match-next = siguiente coincidencia
key-match-previous = coincidencia anterior
key-go-mark = ir a la marca…
key-parent = directorio superior
key-open = entrar o abrir
key-scroll-top = cursor arriba
key-scroll-middle = cursor en medio
key-scroll-bottom = cursor abajo
key-set-mark = poner la marca…
key-back = atrás en el historial
key-forward = adelante en el historial
key-cut = cortar
key-copy = copiar
key-delete-forever = borrar para siempre
key-put = pegar
key-put-move = mover aquí
key-link-absolute = pegar como enlace absoluto
key-link-relative = pegar como enlace relativo
key-visual = selección visual
key-visual-again = repetir la última selección
key-toggle-mark = marcar o desmarcar
key-undo = deshacer
key-redo = rehacer
key-repeat = repetir la última operación
key-rename = renombrar
key-rename-end = renombrar desde el final
key-rename-start = renombrar desde el inicio
key-rename-empty = renombrar desde cero
key-rename-stem = renombrar sin la extensión
key-hidden = mostrar u ocultar ocultos
key-drop-entries = quitar de la lista
key-real-dir = ir al directorio del fichero
key-parent-or-out = subir, o salir de la lista
key-filter = filtrar la lista
key-fuzzy = buscador difuso
key-command-line = línea de órdenes
key-change-pane = cambiar de panel
key-pane-left = panel izquierdo
key-pane-right = panel derecho
key-pane-other = otro panel
key-pane-jobs = panel de operaciones
key-window-focus = al recuadro de Claude
key-window-place = recuadro de Claude fijo o flotante
key-shift = Mayús
key-swap-panes = intercambiar paneles
key-one-pane = un solo panel
key-two-panes = dos paneles
key-split-left = separador a la izquierda
key-split-right = separador a la derecha
key-tab-new = pestaña nueva
key-tab-close = cerrar la pestaña
key-tab-previous = pestaña anterior
key-tab-next = pestaña siguiente
key-view-dual = vista de dos paneles
key-view-miller = vista Miller
key-preview = mostrar u ocultar la preview
key-sync-other = este directorio en el otro panel
key-sync-cursor = abrir en el otro panel
key-sync-jump = abrir en el otro panel y saltar
key-yank-path = copiar la ruta del fichero
key-yank-dir = copiar la ruta del directorio
key-shell = shell aquí
key-edit-beside = editar al lado
key-edit-tab = editar en una pestaña del multiplexor
key-terminal = shell al lado o, sin multiplexor, terminal nueva
key-terminal-tab = shell en una pestaña del multiplexor
key-sort-menu = menú de orden
key-background = abrir en segundo plano
key-dir-size = calcular el tamaño
key-edit-config = editar la configuración
key-wrap = ajuste de línea en la preview
key-view-file = ver
key-edit-file = editar
key-copy-other = copiar al otro panel
key-move-other = mover al otro panel
key-make-dir = crear directorio
key-trash = borrar a la papelera
key-quit-save = salir guardando el estado
key-quit-discard = salir sin guardar
key-suspend = suspender
key-visual-end = terminar la selección
hint-register = elegir el registro
hint-register-add = añadir al registro
hint-first-char = primer carácter del nombre
hint-mark = marca
hint-cut-n = cortar n ficheros
hint-copy-n = copiar n ficheros
hint-delete-n = borrar n ficheros para siempre
sort-name = nombre
sort-iname = nombre (Aa)
sort-ext = extensión
sort-size = tamaño
sort-mtime = fecha
sort-original = orden original

## command line, keys and macros

ex-no-mark = falta el nombre de la marca
ex-no-number = falta un número en el rango
ex-ambiguous = «{ $text }» puede ser varias órdenes
ex-no-command = falta la orden
ex-no-shell-command = falta la orden después de !
shell-off = Las órdenes de shell están desactivadas. Para usarlas, pon shell = true en [behavior] (,c abre la configuración)
macro-typed = lo tecleado tras la orden acabaría siendo código: para usar así %a, pon shell = true en [behavior]
ex-trailing-backslash = sobra una barra al final
ex-open-quote = falta cerrar una comilla
key-unknown = tecla desconocida «{ $text }»
key-empty = el atajo está vacío
key-digit = un atajo no puede empezar por un dígito del 1 al 9: es un contador
macro-lone-percent = un «%» suelto: usa %% para escribirlo
macro-unknown = la macro %{ $c } no existe: %% escribe un «%»
macro-shell-only = %m, %u y %i son para órdenes de shell
macro-many-in-word = varios ficheros no caben en una sola palabra
macro-piped = no se expanden macros si una tubería alimenta a un intérprete
macro-eval = no se expanden macros junto a eval, let, [[ o ((: evalúan los nombres
macro-split-line = no se expanden macros en una orden con líneas partidas con \
macro-comment = no se expanden macros en un comentario
macro-in-program = no se expanden macros dentro de un programa: pásalas como argumento
macro-double-quotes = con "…" y $ no se pueden expandir macros: usa '…'
macro-backquotes = no se puede expandir una macro entre ` `: usa $( )
macro-heredoc = no se puede expandir una macro junto a <<
macro-case = no se puede expandir una macro junto a case dentro de $( )
macro-braces = no se puede expandir una macro junto a ${"{"} {"}"}
macro-ansi-quotes = no se puede expandir una macro junto a $' '
macro-arithmetic = no se puede expandir una macro en una cuenta aritmética
macro-as-program = una macro no puede formar parte del programa que se ejecuta
macro-evaluator = ese programa vuelve a interpretar sus argumentos: no admite macros
macro-index = no se expanden macros como índice

## screen

too-small = Terminal pequeña: hacen falta { $width }×{ $height }
free-space = { $kind } · { $size } libres
mode-normal = NORMAL
mode-visual = VISUAL
mode-filter = FILTRO
mode-menu = MENÚ
mode-command = ORDEN
mode-find = BUSCAR
mode-insert = INSERCIÓN
mode-question = PREGUNTA
mode-jobs = OPERACIONES
mode-comparing = COMPARANDO
mode-claude = CLAUDE
comparing = comparando por contenido… Esc cancela
loading = cargando…
selected =
    { $n ->
        [one] { $n } seleccionado
       *[other] { $n } seleccionados
    }
marked =
    { $n ->
        [one] { $n } marcado
       *[other] { $n } marcados
    }
read-only-mark = solo lectura
empty = vacío
all-filtered = nada pasa el filtro
finder-hidden = con ocultos
finder-busy = buscando…
hints-more = { $title } · y { $n } más
sort-title = Orden { $arrow }
sort-help = Enter elige · r invierte
program-editor = editor
card-type = tipo
card-size = tamaño
card-mode = permisos
card-date = fecha
card-target = destino
kind-fifo = tubería
kind-socket = socket
kind-device = dispositivo
kind-unknown = tipo desconocido
kind-broken-link = enlace roto
kind-big-archive = archivo comprimido grande: entra para verlo
kind-image = imagen
kind-binary = binario
kind-empty-dir = directorio vacío
kind-empty-file = fichero vacío
kind-not-file = ya no es un fichero
viewer-slow = el visor tardó demasiado
archive-too-many = el archivo tiene demasiados miembros
archive-not-one = no es un archivo comprimido
archive-damaged = el archivo está dañado o incompleto, o ferruxe no sabe leerlo
archive-password = está cifrado con una contraseña, y ferruxe no sabe abrirlo
archive-method = ferruxe no conoce ese método de compresión
archive-memory = hace falta demasiada memoria para descomprimirlo
archive-dangling-link = enlace a algo que no está en el archivo
archive-changed = el archivo ha cambiado
archive-not-file = no es un fichero del archivo

## operations panel and conflicts

jobs-title = Operaciones
jobs-more = y { $n } más
state-queued = En cola
state-running = En marcha
state-paused = En pausa
state-waiting = Conflicto
state-syncing = Al disco
state-done = Hecho
state-failed = Con errores
state-cancelled = Cancelado
jobs-to-resolve = { $n } por resolver
jobs-errors =
    { $n ->
        [one] { $n } error
       *[other] { $n } errores
    }
jobs-syncing = copiado, escribiendo en el disco: no lo desmontes
jobs-counting = { $done } · calculando
errors-help = j k recorre · Esc vuelve
conflict-title = Ya existe { $name }
conflict-new = Nuevo:
conflict-old = Hay:
conflict-newer = más nuevo
conflict-directory = directorio
conflict-help = Mayúscula: para todos · Esc: decidir luego

## program

usage =
    Uso: ferruxe [opciones] [directorio] [directorio2]

    Sin directorios recupera la sesión anterior.

      --config <fichero>       usar este config.toml
      --cwd-file <fichero>     escribir al salir el directorio final
      --choose-file <fichero>  escribir ahí el fichero que se abra, y salir
      -h, --help               esta ayuda
      -V, --version            la versión

    ferruxe import-vifmrc [ruta] [--write]
      Traduce un vifmrc. Sin --write solo muestra el resultado y el informe.
    ferruxe mcp [--socket <socket>]
      Conecta Claude Code con un ferruxe donde se haya escrito :claude on.
cli-unknown = opción desconocida: { $text }
cli-needs-file = { $name } necesita un fichero
cli-import-one = import-vifmrc admite una sola ruta
cli-import-options = import-vifmrc solo admite --config y --write
cli-write = --write es de import-vifmrc
cli-mcp-options = mcp solo admite --socket
cli-socket = --socket es de mcp
cli-two-dirs = como mucho dos directorios
app-no-thread = no se puede crear un hilo: { $why }
app-cwd = directorio actual: { $why }
app-state-damaged = estado guardado ilegible, se aparta al salir: { $why }
state-content = su contenido no se entiende
app-state-unsaved = no se pudo guardar el estado: { $why }
app-paste-ignored = lo pegado se ignora fuera de un texto
app-clipboard = portapapeles: { $why }
app-names = lista de nombres: { $why }
app-terminal = terminal: { $why }
app-command-ended = la orden terminó con { $status }
app-named-ended = «{ $title }» terminó con { $status }
app-program-ended = el programa terminó con { $status }
exit-code = código { $n }
exit-signal = señal { $n }
app-set-terminal = define $TERMINAL para usar ,t fuera de un multiplexor
app-not-found = no se encuentra { $name }
press-a-key = Pulsa una tecla para volver a ferruxe

## configuration

config-asked = No se puede usar el fichero de --config: { $what }
config-defaults = { $what }. Se usan los valores de fábrica
config-theme = no se puede leer el tema: { $why }
toml-twice = ya está definida más arriba
toml-equals = sobra un «=»
toml-comma-extra = sobra una coma
toml-comma-missing = falta una coma
toml-no-value = falta el valor: se escribe «clave = valor»
toml-quotes = falta el valor, o es un texto sin comillas
toml-escape = «\» no admite lo que lleva detrás: para una barra, «\\», o el texto entre comillas simples
toml-unclosed = falta cerrar un corchete o una llave
toml-extra = sobra algo en la línea
toml-key = clave mal escrita: letras, números, «-» y «_», o entre comillas
toml-number = número mal escrito
toml-boolean = solo puede ser true o false
toml-text = texto sin cerrar, o con un carácter que no se admite
toml-other = no es TOML válido
config-mark-path = la marca necesita una ruta absoluta
config-mark-letter = una marca es una sola letra, a-z o A-Z
config-key = atajo «{ $keys }»: { $why }
config-icon-type = «type» es dir, exe, reg o link
config-icon = el icono es un solo carácter de una columna
config-icon-glob = el patrón «{ $glob }» no es válido
config-miller = «miller» necesita tres enteros positivos
config-theme-name = el tema es un nombre, no una ruta
config-time = «{ $format }» no es un formato de fecha de strftime
config-rule = la regla necesita «match» y «run»
config-color = un color se escribe «#rrggbb»
config-unknown = no existe «{ $name }»; se admite: { $valid }
config-expects = «{ $name }» espera { $what }
config-a-table = una tabla
config-a-list = una lista
config-a-text = un texto
config-a-boolean = true o false
config-an-integer = un entero entre { $min } y { $max }
config-confine = «confine»: { $why }. Tiene que ser la ruta absoluta de un directorio que exista: la escribe «readlink -f directorio»
config-confine-empty = está vacío
config-confine-relative = «{ $text }» no es una ruta absoluta
config-confine-dots = «{ $text }» lleva «..»
config-confine-type = no es un texto
config-confine-broken = con este error no se sabe qué límite pone: { $why }
config-confine-kept = Sigue el límite de antes, { $limit }. { $what }
config-confine-none = Sigue sin haber límite. { $what }

## import-vifmrc

import-missing = Sin traducir ({ $n }):
import-changed = Traducido con cambios ({ $n }):
import-factory = Ya es así de fábrica ({ $n }):
import-line = línea { $n }: { $text }
import-header = Generado por ferruxe import-vifmrc.
import-overwrite = { $path } ya existe. ¿Sobrescribirlo? [{ $key }/N]
import-yes = sí
import-dry = No se ha escrito nada. Con --write se guarda en { $path }.
import-untouched = No se ha tocado { $path }.
import-written = Escrito { $path }.
import-no-command = ferruxe no tiene esa orden en su configuración
import-mark-file = la marca lleva al directorio, no al fichero
import-mark-form = una marca es una letra, a-z o A-Z, y una ruta
import-no-theme = no hay un tema de ferruxe con ese nombre
import-condition = la condición no se puede evaluar sin ejecutar nada
import-in-unknown-if = está en un «if» cuya condición no se puede evaluar
import-in-false-if = está en una rama de «if» que no se cumple en esta máquina
import-key-no-action = falta lo que hace el atajo
import-key-unknown = ferruxe no conoce esa tecla
import-key-same = el mismo atajo de fábrica
import-shell-off = abre un shell, y de fábrica está desactivado: para usarlo, pon shell = true en [behavior]
import-key-command = ferruxe no entiende esa orden
import-key-keys = ferruxe no conoce alguna de esas teclas
import-command-empty = la orden no tiene definición
import-command-finder = es un buscador difuso: ferruxe tiene el suyo, en «/»
import-command-replaced = otra definición posterior con el mismo nombre la sustituye
import-command-twice = definida dos veces: queda la última
import-command-wrong = ferruxe no la entiende: { $why }
import-rule-empty = faltan los patrones o el programa
import-rule-images = ferruxe ya dibuja las imágenes: borra esta regla para verlas
import-rule-all = ferruxe ya colorea el texto y dibuja las imágenes: esta regla lo tapa
import-rule-mount = ferruxe no monta ficheros comprimidos ni sistemas remotos
import-rule-status = %S no existe: la salida se lee antes de volver
import-rule-mark = se quita { $mark }, que no hace falta
import-rule-absent = «{ $name }» no está instalado: la regla queda inactiva
import-syscalls = ferruxe copia y borra por sí mismo
import-sortnumbers = los nombres se ordenan con los números en orden
import-smartcase = las búsquedas usan smartcase
import-links = entrar en un enlace no resuelve su destino
import-hlsearch = las coincidencias no se resaltan
import-runexec = Intro no ejecuta ficheros
import-wildmenu = la línea de órdenes completa en una ventana
import-classify-empty = «classify» sin valor
import-trashdir = ferruxe usa la papelera del escritorio, la de XDG
import-no-option = ferruxe no tiene esa opción
import-miller = faltan lsize, csize o rsize
import-no-columns = ninguna de esas columnas existe en ferruxe
import-column-widths = las anchuras de las columnas las decide ferruxe
import-icon-unclear = no se entiende
import-icon-regex = las expresiones regulares no sirven para iconos
import-icon-parent = ferruxe no muestra la entrada «..»
import-icon-type = no hay iconos para ese tipo
import-icon-suffix = ferruxe no añade sufijos a los nombres

# Claude
claude-dir-not-ours = el directorio del socket no es tuyo o no es un directorio
claude-went = Claude: a { $path }
claude-marked =
    { $n ->
        [0] Claude: marcas quitadas
        [one] Claude: { $n } fichero marcado
       *[other] Claude: { $n } ficheros marcados
    }
claude-listed =
    { $n ->
        [one] Claude: { $title }, { $n } fichero
       *[other] Claude: { $title }, { $n } ficheros
    }
claude-key-dropped = Claude acaba de cambiar el panel: tecla descartada
claude-practice = Claude: carpeta de prácticas, { $path }
claude-practice-kept = se conserva { $path }: tiene algo que no es del cursillo
ask-claude = ¿Dejar que Claude vea lo que hay en pantalla? Los nombres, tamaños y fechas que consulte salen de esta máquina hacia Anthropic. El contenido de los ficheros, no. No puede cambiar ni abrir nada. En Claude Code, una línea que empieza por «!» ejecuta una orden de shell, aunque ferruxe las tenga desactivadas
claude-usage = uso: claude [curso|on|off]
claude-missing = no se encuentra «claude»: instala Claude Code y prueba otra vez
claude-no-runtime = falta XDG_RUNTIME_DIR, que es donde ferruxe escucharía
claude-on = Claude puede conectarse. :claude off lo apaga
claude-off = Claude desconectado
claude-not-on = Claude no estaba conectado
claude-already = Claude ya está conectado
claude-opened = abriendo Claude Code…
claude-not-listening = Claude no puede conectarse: { $why }
claude-not-opened = no se pudo abrir Claude Code con { $name }: { $why }. ferruxe sigue escuchando; :claude off lo apaga
claude-path = Claude Code no admite esta ruta, que no es UTF-8: { $path }
claude-updated = ferruxe se ha actualizado: ciérralo y ábrelo para usar Claude
config-claude-open = en open tiene que estar %s una vez, suelto y sin comillas: ahí va Claude Code
config-claude-model = model tiene que ser un modelo de Claude Code, como haiku, sonnet u opus
beside-directories = los directorios no se abren en el editor
beside-silent = nvim no contesta: quizá espera una respuesta tuya
beside-failed = { $name } no lo ha abierto: { $why }
fragile-copy = Si se corta la conexión, esta copia se interrumpe. Para evitarlo, cancélala, escribe :multiplexer y repítela.
fragile-move = Si se corta la conexión, este traslado se interrumpe. Para evitarlo, cancélalo, escribe :multiplexer y repítelo.
multiplexer-usage = se escribe :multiplexer, o con uno de estos: tuios, zellij o tmux
multiplexer-choosing = con --choose-file no se pasa a un multiplexor
multiplexer-inside = ferruxe ya está en { $name }
multiplexer-missing = { $name } no está instalado
multiplexer-none = no hay ninguno instalado: tuios, zellij o tmux
multiplexer-busy = No puedo pasar a { $name } con operaciones en marcha: se cortarían. Espera a que acaben o cancélalas (Ctrl-w j y dd), y repite :multiplexer.
multiplexer-claude-busy = No puedo pasar a { $name } mientras Claude trabaja: se cortaría. Espera a que acabe, y repite :multiplexer.
multiplexer-failed = { $name } no ha podido abrirse: { $why }
multiplexer-updated = ferruxe se ha actualizado: ciérralo y ábrelo antes de pasarlo a un multiplexor
multiplexer-left = ferruxe sigue abierto en { $name }. Para volver: { $command }
multiplexer-arrived = En { $name }. Si se corta: { $command }
multiplexer-nobody = ferruxe no ha llegado a abrirse ahí
window-none = Claude no está abierto: se abre con :claude
window-elsewhere = Claude está en la ventana que abre «open» de [claude]: :claude la abre
window-hidden = Claude está escondido: { $key } lo enseña
window-no-room = no hay sitio para dejarlo fijo: sigue flotante hasta que lo haya
window-one-pane = con un solo panel no hay dónde fijarlo: sigue flotante
window-no-suspend = Ctrl-z suspendería a Claude Code y el recuadro se quedaría parado: no se le envía
window-asks = ferruxe pregunta algo: { $key } para contestar
window-ended = Claude (terminado)
claude-not-started = no se pudo abrir Claude Code: { $why }. ferruxe sigue escuchando; :claude off lo apaga
claude-course-inside = Claude ya está abierto: escríbele /ferruxe:cursillo
window-hide = esconder
window-hide-back = esconder y volver a los ficheros
window-fix = fijar
window-files = ficheros
window-enter = entrar
window-close = cerrar
window-any-key = cualquier tecla lo cierra
window-working = Claude trabaja
window-waiting = ● Claude te espera
window-show = mostrar
config-claude-toggle = toggle tiene que ser una sola tecla, con Ctrl o Alt, o de función. No valen Ctrl-c, d, h, i, j, m, w, z ni [
config-claude-taken = { $keys } no se usará: empieza por la tecla que enseña y esconde a Claude, que se cambia con toggle en [claude]
config-claude-multiplexer = multiplexer ya no hace falta: Claude se abre en su propio recuadro, dentro de ferruxe
claude-pick-title = Claude para ferruxe
claude-pick-haiku = rápido y ligero: dudas y búsquedas simples
claude-pick-sonnet = equilibrado: el cursillo y el día a día
claude-pick-opus = búsquedas y preguntas complicadas
claude-pick-own = El que ya uses en Claude Code
claude-pick-effort = Esfuerzo
claude-pick-help = j/k modelo · h/l esfuerzo · Enter
claude-pick-help-model = j/k modelo · Enter
claude-effort-low = bajo
claude-effort-medium = medio
claude-effort-high = alto
claude-effort-xhigh = muy alto
claude-effort-max = máximo
claude-effort-own = el que ya uses
claude-welcome = Claude Code te ayudará con el uso de ferruxe
claude-welcome-keys = Para leer lo dicho: Ctrl-o (q para salir). Más teclas: pregúntale
claude-welcome-course = Cursillo: /ferruxe:cursillo aquí, o :claude curso en ferruxe
