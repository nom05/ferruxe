### Galego

## ops

error-no-space = non queda espazo no disco
error-quota = esgotouse a cota de disco
error-access = permiso denegado
error-not-permitted = operación non permitida
error-not-found = non existe
error-not-text = non é texto UTF-8
error-loop = ligazóns simbólicas en círculo
error-bad-data = o seu contido non é válido ou está incompleto
error-unknown = erro descoñecido
error-system = erro { $n } do sistema
error-damaged-fs = o sistema de ficheiros está danado
error-running = é un programa que está en marcha
error-bad-name = o sistema de ficheiros non admite ese nome
error-too-many-links = ten demasiadas ligazóns
error-too-many-arguments = son demasiados ficheiros para unha soa orde
error-no-exec = o sistema non sabe executalo
error-no-memory = falta memoria
error-try-again = o sistema está ocupado: volve intentalo
error-interrupted = interrompido
error-pipe = o outro programa deixou de ler
error-no-device = o dispositivo non está dispoñible
error-no-key = está cifrado e falta a clave
error-network = o disco de rede non responde
error-exists = xa existe
error-read-only = o sistema de ficheiros é de só lectura
error-io = erro de lectura ou escritura do disco
error-not-empty = o directorio non está baleiro
error-busy = está en uso
error-name-too-long = o nome é longo de máis
error-not-dir = non é un directorio
error-is-dir = é un directorio
error-too-big = grande de máis para ese sistema de ficheiros
error-other-fs = está noutro sistema de ficheiros
error-too-many-open = demasiados ficheiros abertos
error-unsupported = o sistema de ficheiros non o admite
error-internal = erro interno
error-at = { $path }: { $why }
ops-nothing-touched = { $why }: non se tocou nada
ops-not-regular = xa non é un ficheiro normal
ops-socket = os sockets non se copian
ops-unknown-type = tipo de ficheiro descoñecido
ops-inside-itself = non se pode poñer dentro de si mesmo
ops-holds-source = contén o orixinal: non se sobrescribe
ops-cannot-trash-old = non se pode gardar no lixo o que había: { $why }
ops-not-synced = non se puido asegurar no disco: consérvase o orixinal
ops-changed-kept = cambiou durante a copia: consérvase o orixinal
ops-changed = cambiou durante a copia
ops-incomplete-kept = non se copiou enteiro: consérvase o orixinal
ops-undeletable-kept = non tes permiso para borralo: consérvase o orixinal enteiro
ops-changed-partly-kept = cambiou durante a copia: consérvase o que non se copiou
ops-already-in-trash = xa está no lixo: D bórrao para sempre
ops-renamed-partly = renomeado só en parte: u volve atrás
ops-undone-partly = desfeito só en parte
ops-cancelled = cancelado
ops-not-moved = non se puido mover
ops-gone = { $path } xa non está
ops-has-changed = { $path } cambiou
ops-exists-again = { $path } volve existir
ops-listed-twice = está dúas veces na lista
ops-same-target = é o destino de dous ficheiros
ops-archive-read-only = un arquivo comprimido é de só lectura: cópiase, non se move
ops-lost-xattrs =
    { $n ->
        [one] non se conserva os atributos estendidos en { $n } ficheiro
       *[other] non se conserva os atributos estendidos en { $n } ficheiros
    }
ops-lost-acl =
    { $n ->
        [one] non se conserva a lista de acceso (ACL) en { $n } ficheiro
       *[other] non se conserva a lista de acceso (ACL) en { $n } ficheiros
    }
ops-lost-owner =
    { $n ->
        [one] non se conserva o propietario en { $n } ficheiro
       *[other] non se conserva o propietario en { $n } ficheiros
    }
ops-lost-mode =
    { $n ->
        [one] non se conserva os permisos en { $n } ficheiro
       *[other] non se conserva os permisos en { $n } ficheiros
    }
ops-lost-date =
    { $n ->
        [one] non se conserva a data en { $n } ficheiro
       *[other] non se conserva a data en { $n } ficheiros
    }

## jobs

job-copy =
    { $n ->
        [one] Copiar { $n } ficheiro a { $place }
       *[other] Copiar { $n } ficheiros a { $place }
    }
    .doing = Copiando
    .rest =
        { $n ->
            [one] { $n } ficheiro a { $place }
           *[other] { $n } ficheiros a { $place }
        }
job-move =
    { $n ->
        [one] Mover { $n } ficheiro a { $place }
       *[other] Mover { $n } ficheiros a { $place }
    }
    .doing = Movendo
    .rest =
        { $n ->
            [one] { $n } ficheiro a { $place }
           *[other] { $n } ficheiros a { $place }
        }
job-trash =
    { $n ->
        [one] Enviar { $n } ficheiro ao lixo
       *[other] Enviar { $n } ficheiros ao lixo
    }
    .doing = Enviando
    .rest =
        { $n ->
            [one] { $n } ficheiro ao lixo
           *[other] { $n } ficheiros ao lixo
        }
job-delete =
    { $n ->
        [one] Borrar { $n } ficheiro para sempre
       *[other] Borrar { $n } ficheiros para sempre
    }
    .doing = Borrando
    .rest =
        { $n ->
            [one] { $n } ficheiro para sempre
           *[other] { $n } ficheiros para sempre
        }
job-link =
    { $n ->
        [one] Ligar { $n } ficheiro en { $place }
       *[other] Ligar { $n } ficheiros en { $place }
    }
job-rename = Renomear { $path }
job-rename-to = Renomear { $path } a { $name }
job-rename-many =
    { $n ->
        [one] Renomear { $n } ficheiro en { $place }
       *[other] Renomear { $n } ficheiros en { $place }
    }
job-create = Crear { $path }
job-create-many =
    { $n ->
        [one] Crear { $n } elemento
       *[other] Crear { $n } elementos
    }
job-chmod =
    { $n ->
        [one] Permisos de { $n } ficheiro cambiados
       *[other] Permisos de { $n } ficheiros cambiados
    }
job-empty-trash = Baleirar o lixo
done-copy =
    { $n ->
        [one] { $n } ficheiro copiado
       *[other] { $n } ficheiros copiados
    }
done-move =
    { $n ->
        [one] { $n } ficheiro movido
       *[other] { $n } ficheiros movidos
    }
done-link =
    { $n ->
        [one] { $n } ficheiro ligado
       *[other] { $n } ficheiros ligados
    }
done-rename =
    { $n ->
        [one] { $n } ficheiro renomeado
       *[other] { $n } ficheiros renomeados
    }
done-trash =
    { $n ->
        [one] { $n } ficheiro ao lixo
       *[other] { $n } ficheiros ao lixo
    }
done-delete =
    { $n ->
        [one] { $n } ficheiro borrado para sempre
       *[other] { $n } ficheiros borrados para sempre
    }
done-and-skipped = { $what }, { $n } sen tocar
done-only-skipped =
    { $n ->
        [one] { $n } ficheiro sen tocar
       *[other] { $n } ficheiros sen tocar
    }
done-cut = { $what } · p pega, u desfai
done-undoable = { $what } · u desfai
done-undone = desfeito: { $what }
done-redone = refeito: { $what }
done-cancelled = cancelado: { $what }
more-errors =
    { $n ->
        [one] { $what } (e { $n } erro máis)
       *[other] { $what } (e { $n } erros máis)
    }
more-warnings =
    { $n ->
        [one] { $what } (e { $n } aviso máis)
       *[other] { $what } (e { $n } avisos máis)
    }
synced = { $path }: todo escrito no disco, xa se pode desmontar
sync-failed = { $path }: non se puido escribir todo: { $why }
no-trash-there =
    { $n ->
        [one] aí non hai lixo: { $n } ficheiro sen borrar · D borra para sempre
       *[other] aí non hai lixo: { $n } ficheiros sen borrar · D borra para sempre
    }

## questions

ask-delete-one = Borrar «{ $name }» para sempre? Non se pode desfacer
ask-delete-many =
    { $n ->
        [one] Borrar { $n } ficheiro para sempre? Non se pode desfacer
       *[other] Borrar { $n } ficheiros para sempre? Non se pode desfacer
    }
ask-empty-trash = Baleirar o lixo? Todo o que hai en { $path } e no deste disco bórrase para sempre. Non se pode desfacer
ask-empty-trash-inside = Baleirar os lixos que están dentro de { $limit }? Todo o que hai neles bórrase para sempre. Os de fóra non se tocan. Non se pode desfacer
ask-same-names = Hai { $n } ficheiros co nome repetido, como «{ $name }». Numeralos?
ask-edit-again = { $why }. Volver editar a lista?
ask-quit =
    { $n ->
        [one] Hai unha operación en marcha. Cancelar e saír?
       *[other] Hai { $n } operacións en marcha. Cancelar e saír?
    }
confirm = Confirmar
confirm-yes = { $key } si · outra tecla, non
    .key = s
choice-overwrite = sobrescribir
    .key = s
choice-skip = omitir
    .key = o
choice-rename = renomear
    .key = r
choice-newest = máis recente
    .key = m
choice-merge = fusionar
    .key = f
choice-compare = comparar
    .key = c

## notices

nothing-done = non se fixo nada
name-empty = o nome está baleiro
name-reserved = ese nome está reservado
name-slash = un nome non pode levar «/»
name-nul = un nome non pode levar un byte nulo
marked-hidden = hai marcados que o filtro oculta: Esc desmárcaos
no-file = non hai ningún ficheiro
yanked =
    { $n ->
        [one] { $n } ficheiro ao rexistro · p copia, P move
       *[other] { $n } ficheiros ao rexistro · p copia, P move
    }
still-cutting = aínda se está cortando: agarda a que remate
nothing-to-put = non hai nada que pegar
register-empty = o rexistro { $name } está baleiro
no-link-to-trash = está no lixo: non se liga
already-there = xa está nese directorio
nothing-to-repeat = non hai ningunha operación que repetir
clipboard-path = ao portapapeis: { $path }
clipboard-paths =
    { $n ->
        [one] { $n } ruta ao portapapeis
       *[other] { $n } rutas ao portapapeis
    }
undo-busy = hai unha operación en marcha: agarda ou cancélaa con Ctrl-w j
nothing-to-redo = non hai nada que refacer
nothing-to-undo = non hai nada que desfacer
conflicts-waiting = hai conflitos por resolver: Ctrl-w j e Enter
no-jobs = non hai operacións en marcha
only-queued-move = só se reordena o que está na cola
no-errors = sen erros nin conflitos
conflict-left = conflito sen resolver: Ctrl-w j e Enter para volver
choice-refused = esa opción non vale para este conflito
bulk-missing = faltan liñas: hai { $have } e deben ser { $want }
bulk-extra = sobran liñas: hai { $have } e deben ser { $want }
bulk-return = «{ $name }»: leva un retorno de carro
bulk-bad-name = «{ $name }»: { $why }
bulk-repeated = «{ $name }» está repetido
bulk-exists = «{ $name }» xa existe
bulk-other-dir = «{ $name }»: aquí só se cambia o nome, non o directorio
bulk-newline = «{ $name }» leva un salto de liña: renoméao á parte con cw
bulk-nested = hai elixido un directorio e algo de dentro: renómeaos por separado
bulk-cancelled = renomeado cancelado: non se tocou nada
bulk-nothing = nada que renomear
compare-in-archive = non se compara o que está dentro dun arquivo comprimido
compare-same = os dous paneis están no mesmo directorio
compare-in-list = para comparar, sae antes da lista con gh
compare-cancelled = comparación cancelada
compare-failed = comparar: { $why }
compare-equal = os dous directorios son iguais
compare-done = { $here } neste panel e { $there } no outro
compare-marked =
    { $n ->
        [one] { $n } diferenza marcada
       *[other] { $n } diferenzas marcadas
    }
compare-marked-cut = { $n } diferenzas marcadas: hai máis
editor-needs-terminal = o editor precisa o terminal: ábreo con Intro
not-a-command = «{ $text }» non é unha orde
mark-set = marca { $name } posta
no-last-find = non hai ningún f nin F que repetir
mark-missing = a marca { $name } non existe
mark-elsewhere = a marca { $name } está noutro directorio
mark-not-listed = a marca { $name } non está na lista
mark-file-gone = o ficheiro da marca { $name } non está
no-name-starts = ningún nome comeza por «{ $c }» nese sentido
link-broken = a ligazón está rota
not-openable = non é un ficheiro normal: non se abre
not-regular = non é un ficheiro normal
no-more-history = non hai máis historial
outside-limit = Fóra do límite, { $limit }. Pono confine na configuración (,c)
outside-limit-file = { $why }. Non se tocou nada: { $path }
outside-limit-moved = O panel pasa ao límite, { $limit }: estaba fóra. Pono confine na configuración (,c)
trash-outside = Non hai ningún lixo dentro do límite, { $limit }: non se baleirou nada. Pono confine na configuración (,c)
no-finder-in-archive = o buscador non entra nos arquivos comprimidos
open-inside-with-enter = dentro dun arquivo comprimido, ábreo con Intro
measuring = calculando o tamaño de { $path }…
wrap-on = axuste de liña activado
wrap-off = axuste de liña desactivado
no-last-selection = non hai ningunha selección anterior
read-only-copy = copia de só lectura: o que cambies non volve ao arquivo
config-reloaded = configuración recargada
and-more = { $what } (e { $n } máis)
file-gone = o ficheiro xa non está
archives-read-only = os arquivos comprimidos son de só lectura
archives-no-commands = os arquivos comprimidos son de só lectura: sen ordes dentro
prompt-mkdir = crear directorio:
prompt-find = buscar:
bad-regex = «{ $text }» non é unha expresión regular
command-loops = «{ $name }» chámase a si mesma sen fin
command-gone = «{ $name }» xa non existe
mark-not-here = a marca { $name } non está aquí
list-empty = { $title }: non hai nada
list-find = buscar «{ $text }»
list-compare = diferenzas con { $path }
list-count =
    { $n ->
        [one] { $n } ficheiro
       *[other] { $n } ficheiros
    }
list-count-of = { $n } de { $total }
list-count-unfinished = { $n } de { $total }, sen rematar
list-count-cut = { $n }, recortada
list-no-files = { $what }: ningún ficheiro na saída
list-not-files =
    { $n ->
        [one] { $n } liña da saída non leva a ningún ficheiro
       *[other] { $n } liñas da saída non levan a ningún ficheiro
    }
list-outside =
    { $n ->
        [one] { $n } ficheiro descartado: está fóra do límite, { $limit }. Pono confine na configuración (,c)
       *[other] { $n } ficheiros descartados: están fóra do límite, { $limit }. Pono confine na configuración (,c)
    }
list-outside-too = { $what }. Ademais, { $also }
list-only = iso só serve nunha lista
list-shows-hidden = unha lista amosa sempre os ocultos
list-not-a-dir = unha lista non é un directorio: non se pode poñer nada nela
list-dropped =
    { $n ->
        [one] { $n } ficheiro fóra da lista, sen tocalo
       *[other] { $n } ficheiros fóra da lista, sen tocalos
    }
list-missing =
    { $n ->
        [one] xa non existe { $path }: non se tocou nada
       *[other] xa non existen { $n }, como { $path }: non se tocou nada
    }
no-previous-dir = non hai directorio anterior
needs-name = «{ $name }» precisa un nome
one-target = «{ $name }» admite un só destino
register-letter = o rexistro é unha letra
rename-many-editor = para varios, «rename» sen nome abre o editor
rename-bad = «rename» precisa un nome, sen «/»
usage-chmod = uso: chmod 755, ou chmod u+x,go-w
bad-mode = «{ $text }» non son permisos
bad-sort = non se ordena por «{ $text }»
bad-focus = «focus { $text }»: usa other, left ou right
usage-mark = uso: mark letra [directorio [ficheiro]]
list-marks = Marcas
list-registers = Rexistros
list-messages = Mensaxes
list-undo = Pódese desfacer
list-commands = Ordes
compare-no-args = «compare» compara os dous paneis: non leva argumentos
trash-unknown = «trash { $text }» non existe: usa trash empty
empty-no-args = «empty» non leva argumentos
does-nothing-yet = «{ $name }» aínda non fai nada
busy-wait = hai unha operación en marcha: agarda a que remate
needs-number = «{ $name }» precisa un número
unknown-option = non se coñece a opción «{ $name }»
no-search = non hai nada que repetir: usa :search
search-not-found = «{ $text }» non está
output-late = a saída de «{ $title }» chega tarde: descártase

## commands

cmd-cd = cambiar de directorio
cmd-multiplexer = pasar a tuios, zellij ou tmux
cmd-claude = que Claude vexa o panel, ao lado
cmd-pwd = amosar o directorio
cmd-mkdir = crear directorios
cmd-touch = crear ficheiros baleiros
cmd-copy = copiar a outro sitio
cmd-compare = comparar co outro panel
cmd-move = mover a outro sitio
cmd-delete = ao lixo
cmd-rename = renomear
cmd-chmod = cambiar permisos
cmd-sort = ordenar a lista
cmd-filter = filtrar a lista
cmd-search = buscar na lista
cmd-select = seleccionar
cmd-unselect = quitar a selección
cmd-sync = levar o outro panel
cmd-focus = cambiar de panel
cmd-mark = pór unha marca
cmd-marks = ver as marcas
cmd-registers = ver os rexistros
cmd-tabnew = lapela nova
cmd-tabclose = pechar a lapela
cmd-view = vista previa no outro panel
cmd-shell = abrir un shell
cmd-edit = editar
cmd-file = abrir cun programa
cmd-trash = ver ou baleirar o lixo
cmd-empty = baleirar o lixo
cmd-jobs = panel de operacións
cmd-undolist = ver o que se pode desfacer
cmd-messages = ver as mensaxes
cmd-back = atrás no historial
cmd-forward = adiante no historial
cmd-set = cambiar unha opción
cmd-help = axuda
cmd-reload = reler a configuración
cmd-q = pechar a lapela ou saír
cmd-qa = saír
cmd-wq = gardar e saír
cmd-x = gardar e saír

## keys

key-down = baixar
key-up = subir
key-first-n = principio ou posición n
key-first = principio
key-last-n = final ou posición n
key-last = final
key-half-down = media páxina abaixo
key-page-down = páxina abaixo
key-page-up = páxina arriba
key-find-next = seguinte que comeza por…
key-find-previous = anterior que comeza por…
key-find-again = repetir f/F
key-find-reverse = repetir f/F ao revés
key-match-next = seguinte coincidencia
key-match-previous = coincidencia anterior
key-go-mark = ir á marca…
key-parent = directorio superior
key-open = entrar ou abrir
key-scroll-top = cursor arriba
key-scroll-middle = cursor no medio
key-scroll-bottom = cursor abaixo
key-set-mark = pór a marca…
key-back = atrás no historial
key-forward = adiante no historial
key-cut = cortar
key-copy = copiar
key-delete-forever = borrar para sempre
key-put = pegar
key-put-move = mover aquí
key-link-absolute = pegar como ligazón absoluta
key-link-relative = pegar como ligazón relativa
key-visual = selección visual
key-visual-again = repetir a última selección
key-toggle-mark = marcar ou desmarcar
key-undo = desfacer
key-redo = refacer
key-repeat = repetir a última operación
key-rename = renomear
key-rename-end = renomear desde o final
key-rename-start = renomear desde o inicio
key-rename-empty = renomear desde cero
key-rename-stem = renomear sen a extensión
key-hidden = amosar ou agochar ocultos
key-drop-entries = quitar da lista
key-real-dir = ir ao directorio do ficheiro
key-parent-or-out = subir, ou saír da lista
key-filter = filtrar a lista
key-fuzzy = buscador difuso
key-command-line = liña de ordes
key-change-pane = cambiar de panel
key-pane-left = panel esquerdo
key-pane-right = panel dereito
key-pane-other = outro panel
key-pane-jobs = panel de operacións
key-window-focus = á caixa de Claude
key-window-place = caixa de Claude fixa ou flotante
key-shift = Maiús
key-swap-panes = intercambiar paneis
key-one-pane = un só panel
key-two-panes = dous paneis
key-split-left = separador á esquerda
key-split-right = separador á dereita
key-tab-new = lapela nova
key-tab-close = pechar a lapela
key-tab-previous = lapela anterior
key-tab-next = lapela seguinte
key-view-dual = vista de dous paneis
key-view-miller = vista Miller
key-preview = amosar ou agochar a vista previa
key-sync-other = este directorio no outro panel
key-sync-cursor = abrir no outro panel
key-sync-jump = abrir no outro panel e saltar
key-yank-path = copiar a ruta do ficheiro
key-yank-dir = copiar a ruta do directorio
key-shell = shell aquí
key-edit-beside = editar ao lado
key-edit-tab = editar nunha lapela do multiplexor
key-terminal = shell ao lado ou, sen multiplexor, terminal novo
key-terminal-tab = shell nunha lapela do multiplexor
key-sort-menu = menú de orde
key-background = abrir en segundo plano
key-dir-size = calcular o tamaño
key-edit-config = editar a configuración
key-wrap = axuste de liña na vista previa
key-view-file = ver
key-edit-file = editar
key-copy-other = copiar ao outro panel
key-move-other = mover ao outro panel
key-make-dir = crear directorio
key-trash = borrar ao lixo
key-quit-save = saír gardando o estado
key-quit-discard = saír sen gardar
key-suspend = suspender
key-visual-end = rematar a selección
hint-register = elixir o rexistro
hint-register-add = engadir ao rexistro
hint-first-char = primeiro carácter do nome
hint-mark = marca
hint-cut-n = cortar n ficheiros
hint-copy-n = copiar n ficheiros
hint-delete-n = borrar n ficheiros para sempre
sort-name = nome
sort-iname = nome (Aa)
sort-ext = extensión
sort-size = tamaño
sort-mtime = data
sort-original = orde orixinal

## command line, keys and macros

ex-no-mark = falta o nome da marca
ex-no-number = falta un número no rango
ex-ambiguous = «{ $text }» pode ser varias ordes
ex-no-command = falta a orde
ex-no-shell-command = falta a orde despois de !
shell-off = As ordes de shell están desactivadas. Para usalas, pon shell = true en [behavior] (,c abre a configuración)
macro-typed = o tecleado tras a orde acabaría sendo código: para usar así %a, pon shell = true en [behavior]
ex-trailing-backslash = sobra unha barra ao final
ex-open-quote = falta pechar unha comiña
key-unknown = tecla descoñecida «{ $text }»
key-empty = o atallo está baleiro
key-digit = un atallo non pode comezar por un díxito do 1 ao 9: é un contador
macro-lone-percent = un «%» solto: usa %% para escribilo
macro-unknown = a macro %{ $c } non existe: %% escribe un «%»
macro-shell-only = %m, %u e %i son para ordes de shell
macro-many-in-word = varios ficheiros non caben nunha soa palabra
macro-piped = non se expanden macros se unha canalización alimenta un intérprete
macro-eval = non se expanden macros xunto a eval, let, [[ ou ((: avalían os nomes
macro-split-line = non se expanden macros nunha orde con liñas partidas con \
macro-comment = non se expanden macros nun comentario
macro-in-program = non se expanden macros dentro dun programa: pásaas como argumento
macro-double-quotes = con "…" e $ non se poden expandir macros: usa '…'
macro-backquotes = non se pode expandir unha macro entre ` `: usa $( )
macro-heredoc = non se pode expandir unha macro xunto a <<
macro-case = non se pode expandir unha macro xunto a case dentro de $( )
macro-braces = non se pode expandir unha macro xunto a ${"{"} {"}"}
macro-ansi-quotes = non se pode expandir unha macro xunto a $' '
macro-arithmetic = non se pode expandir unha macro nunha conta aritmética
macro-as-program = unha macro non pode formar parte do programa que se executa
macro-evaluator = ese programa volve interpretar os seus argumentos: non admite macros
macro-index = non se expanden macros como índice

## screen

too-small = Terminal pequeno: fan falta { $width }×{ $height }
free-space = { $kind } · { $size } libres
mode-normal = NORMAL
mode-visual = VISUAL
mode-filter = FILTRO
mode-menu = MENÚ
mode-command = ORDE
mode-find = BUSCAR
mode-insert = INSERCIÓN
mode-question = PREGUNTA
mode-jobs = OPERACIÓNS
mode-comparing = COMPARANDO
mode-claude = CLAUDE
comparing = comparando por contido… Esc cancela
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
read-only-mark = só lectura
empty = baleiro
all-filtered = nada pasa o filtro
finder-hidden = con ocultos
finder-busy = buscando…
hints-more = { $title } · e { $n } máis
sort-title = Orde { $arrow }
sort-help = Enter elixe · r inverte
program-editor = editor
card-type = tipo
card-size = tamaño
card-mode = permisos
card-date = data
card-target = destino
kind-fifo = tubaxe
kind-socket = socket
kind-device = dispositivo
kind-unknown = tipo descoñecido
kind-broken-link = ligazón rota
kind-big-archive = arquivo comprimido grande: entra para velo
kind-image = imaxe
kind-binary = binario
kind-empty-dir = directorio baleiro
kind-empty-file = ficheiro baleiro
kind-not-file = xa non é un ficheiro
viewer-slow = o visor tardou de máis
archive-too-many = o arquivo ten demasiados membros
archive-not-one = non é un arquivo comprimido
archive-damaged = o arquivo está danado ou incompleto, ou ferruxe non sabe lelo
archive-password = está cifrado cun contrasinal, e ferruxe non sabe abrilo
archive-method = ferruxe non coñece ese método de compresión
archive-memory = fai falta demasiada memoria para descomprimilo
archive-dangling-link = ligazón a algo que non está no arquivo
archive-changed = o arquivo cambiou
archive-not-file = non é un ficheiro do arquivo

## operations panel and conflicts

jobs-title = Operacións
jobs-more = e { $n } máis
state-queued = Na cola
state-running = En marcha
state-paused = En pausa
state-waiting = Conflito
state-syncing = Ao disco
state-done = Feito
state-failed = Con erros
state-cancelled = Cancelado
jobs-to-resolve = { $n } por resolver
jobs-errors =
    { $n ->
        [one] { $n } erro
       *[other] { $n } erros
    }
jobs-syncing = copiado, escribindo no disco: non o desmontes
jobs-counting = { $done } · calculando
errors-help = j k percorre · Esc volve
conflict-title = Xa existe { $name }
conflict-new = Novo:
conflict-old = Hai:
conflict-newer = máis novo
conflict-directory = directorio
conflict-help = Maiúscula: para todos · Esc: decidir despois

## program

usage =
    Uso: ferruxe [opcións] [directorio] [directorio2]

    Sen directorios recupera a sesión anterior.

      --config <ficheiro>       usar este config.toml
      --cwd-file <ficheiro>     escribir ao saír o directorio final
      --choose-file <ficheiro>  escribir aí o ficheiro que se abra, e saír
      -h, --help                esta axuda
      -V, --version             a versión

    ferruxe import-vifmrc [ruta] [--write]
      Traduce un vifmrc. Sen --write só amosa o resultado e o informe.
    ferruxe mcp [--socket <socket>]
      Conecta Claude Code cun ferruxe onde se escribise :claude on.
cli-unknown = opción descoñecida: { $text }
cli-needs-file = { $name } precisa un ficheiro
cli-import-one = import-vifmrc admite unha soa ruta
cli-import-options = import-vifmrc só admite --config e --write
cli-write = --write é de import-vifmrc
cli-mcp-options = mcp só admite --socket
cli-socket = --socket é de mcp
cli-two-dirs = como moito dous directorios
app-no-thread = non se pode crear un fío: { $why }
app-cwd = directorio actual: { $why }
app-state-damaged = estado gardado ilexible, apártase ao saír: { $why }
state-content = o seu contido non se entende
app-state-unsaved = non se puido gardar o estado: { $why }
app-paste-ignored = o pegado ignórase fóra dun texto
app-clipboard = portapapeis: { $why }
app-names = lista de nomes: { $why }
app-terminal = terminal: { $why }
app-command-ended = a orde rematou con { $status }
app-named-ended = «{ $title }» rematou con { $status }
app-program-ended = o programa rematou con { $status }
exit-code = código { $n }
exit-signal = sinal { $n }
app-set-terminal = define $TERMINAL para usar ,t fóra dun multiplexor
app-not-found = non se atopa { $name }
press-a-key = Preme unha tecla para volver a ferruxe

## configuration

config-asked = Non se pode usar o ficheiro de --config: { $what }
config-defaults = { $what }. Úsanse os valores de fábrica
config-theme = non se pode ler o tema: { $why }
toml-twice = xa está definida máis arriba
toml-equals = sobra un «=»
toml-comma-extra = sobra unha coma
toml-comma-missing = falta unha coma
toml-no-value = falta o valor: escríbese «clave = valor»
toml-quotes = falta o valor, ou é un texto sen comiñas
toml-escape = «\» non admite o que leva detrás: para unha barra, «\\», ou o texto entre comiñas simples
toml-unclosed = falta pechar un corchete ou unha chave
toml-extra = sobra algo na liña
toml-key = clave mal escrita: letras, números, «-» e «_», ou entre comiñas
toml-number = número mal escrito
toml-boolean = só pode ser true ou false
toml-text = texto sen pechar, ou cun carácter que non se admite
toml-other = non é TOML válido
config-mark-path = a marca precisa unha ruta absoluta
config-mark-letter = unha marca é unha soa letra, a-z ou A-Z
config-key = atallo «{ $keys }»: { $why }
config-icon-type = «type» é dir, exe, reg ou link
config-icon = a icona é un só carácter dunha columna
config-icon-glob = o patrón «{ $glob }» non é válido
config-miller = «miller» precisa tres enteiros positivos
config-theme-name = o tema é un nome, non unha ruta
config-time = «{ $format }» non é un formato de data de strftime
config-rule = a regra precisa «match» e «run»
config-color = unha cor escríbese «#rrggbb»
config-unknown = non existe «{ $name }»; admítese: { $valid }
config-expects = «{ $name }» agarda { $what }
config-a-table = unha táboa
config-a-list = unha lista
config-a-text = un texto
config-a-boolean = true ou false
config-an-integer = un enteiro entre { $min } e { $max }
config-confine = «confine»: { $why }. Ten que ser a ruta absoluta dun directorio que exista: escríbea «readlink -f directorio»
config-confine-empty = está baleiro
config-confine-relative = «{ $text }» non é unha ruta absoluta
config-confine-dots = «{ $text }» leva «..»
config-confine-type = non é un texto
config-confine-broken = con este erro non se sabe que límite pon: { $why }
config-confine-kept = Segue o límite de antes, { $limit }. { $what }
config-confine-none = Segue sen haber límite. { $what }

## import-vifmrc

import-missing = Sen traducir ({ $n }):
import-changed = Traducido con cambios ({ $n }):
import-factory = Xa é así de fábrica ({ $n }):
import-line = liña { $n }: { $text }
import-header = Xerado por ferruxe import-vifmrc.
import-overwrite = { $path } xa existe. Sobrescribilo? [{ $key }/N]
import-yes = si
import-dry = Non se escribiu nada. Con --write gárdase en { $path }.
import-untouched = Non se tocou { $path }.
import-written = Escrito { $path }.
import-no-command = ferruxe non ten esa orde na súa configuración
import-mark-file = a marca leva ao directorio, non ao ficheiro
import-mark-form = unha marca é unha letra, a-z ou A-Z, e unha ruta
import-no-theme = non hai un tema de ferruxe con ese nome
import-condition = a condición non se pode avaliar sen executar nada
import-in-unknown-if = está nun «if» cuxa condición non se pode avaliar
import-in-false-if = está nunha rama de «if» que non se cumpre nesta máquina
import-key-no-action = falta o que fai o atallo
import-key-unknown = ferruxe non coñece esa tecla
import-key-same = o mesmo atallo de fábrica
import-shell-off = abre un shell, e de fábrica está desactivado: para usalo, pon shell = true en [behavior]
import-key-command = ferruxe non entende esa orde
import-key-keys = ferruxe non coñece algunha desas teclas
import-command-empty = a orde non ten definición
import-command-finder = é un buscador difuso: ferruxe ten o seu, en «/»
import-command-replaced = outra definición posterior co mesmo nome substitúea
import-command-twice = definida dúas veces: queda a última
import-command-wrong = ferruxe non a entende: { $why }
import-rule-empty = faltan os patróns ou o programa
import-rule-images = ferruxe xa debuxa as imaxes: borra esta regra para velas
import-rule-all = ferruxe xa colorea o texto e debuxa as imaxes: esta regra tápao
import-rule-mount = ferruxe non monta ficheiros comprimidos nin sistemas remotos
import-rule-status = %S non existe: a saída lese antes de volver
import-rule-mark = quítase { $mark }, que non fai falta
import-rule-absent = «{ $name }» non está instalado: a regra queda inactiva
import-syscalls = ferruxe copia e borra por si mesmo
import-sortnumbers = os nomes ordénanse cos números en orde
import-smartcase = as buscas usan smartcase
import-links = entrar nunha ligazón non resolve o seu destino
import-hlsearch = as coincidencias non se resaltan
import-runexec = Intro non executa ficheiros
import-wildmenu = a liña de ordes completa nunha xanela
import-classify-empty = «classify» sen valor
import-trashdir = ferruxe usa o lixo do escritorio, o de XDG
import-no-option = ferruxe non ten esa opción
import-miller = faltan lsize, csize ou rsize
import-no-columns = ningunha desas columnas existe en ferruxe
import-column-widths = as anchuras das columnas decídeas ferruxe
import-icon-unclear = non se entende
import-icon-regex = as expresións regulares non serven para iconas
import-icon-parent = ferruxe non amosa a entrada «..»
import-icon-type = non hai iconas para ese tipo
import-icon-suffix = ferruxe non engade sufixos aos nomes

# Claude
claude-dir-not-ours = o directorio do socket non é teu ou non é un directorio
claude-went = Claude: a { $path }
claude-marked =
    { $n ->
        [0] Claude: marcas quitadas
        [one] Claude: { $n } ficheiro marcado
       *[other] Claude: { $n } ficheiros marcados
    }
claude-listed =
    { $n ->
        [one] Claude: { $title }, { $n } ficheiro
       *[other] Claude: { $title }, { $n } ficheiros
    }
claude-key-dropped = Claude acaba de cambiar o panel: tecla descartada
claude-practice = Claude: directorio de prácticas, { $path }
claude-practice-kept = consérvase { $path }: ten algo que non é do cursiño
ask-claude = Deixar que Claude vexa o que hai na pantalla? Os nomes, tamaños e datas que consulte saen desta máquina cara a Anthropic. O contido dos ficheiros, non. Non pode cambiar nin abrir nada. En Claude Code, unha liña que comeza por «!» executa unha orde de shell, aínda que ferruxe as teña desactivadas
claude-usage = uso: claude [curso|on|off]
claude-missing = non se atopa «claude»: instala Claude Code e proba outra vez
claude-no-runtime = falta XDG_RUNTIME_DIR, que é onde ferruxe escoitaría
claude-on = Claude pode conectarse. :claude off apágao
claude-off = Claude desconectado
claude-not-on = Claude non estaba conectado
claude-already = Claude xa está conectado
claude-opened = abrindo Claude Code…
claude-not-listening = Claude non pode conectarse: { $why }
claude-not-opened = non se puido abrir Claude Code con { $name }: { $why }. ferruxe segue escoitando; :claude off apágao
claude-path = Claude Code non admite esta ruta, que non é UTF-8: { $path }
claude-updated = ferruxe actualizouse: péchao e ábreo para usar Claude
config-claude-open = en open ten que estar %s unha vez, solto e sen comiñas: aí vai Claude Code
config-claude-model = model ten que ser un modelo de Claude Code, como haiku, sonnet ou opus
beside-directories = os directorios non se abren no editor
beside-silent = nvim non contesta: se cadra agarda unha resposta túa
beside-failed = { $name } non o abriu: { $why }
fragile-copy = Se se corta a conexión, esta copia interrómpese. Para evitalo, cancélaa, escribe :multiplexer e repítea.
fragile-move = Se se corta a conexión, este traslado interrómpese. Para evitalo, cancélao, escribe :multiplexer e repíteo.
multiplexer-usage = escríbese :multiplexer, ou cun destes: tuios, zellij ou tmux
multiplexer-choosing = con --choose-file non se pasa a un multiplexor
multiplexer-inside = ferruxe xa está en { $name }
multiplexer-missing = { $name } non está instalado
multiplexer-none = non hai ningún instalado: tuios, zellij ou tmux
multiplexer-busy = Non podo pasar a { $name } con operacións en marcha: cortaríanse. Agarda a que acaben ou cancélaas (Ctrl-w j e dd), e repite :multiplexer.
multiplexer-claude-busy = Non podo pasar a { $name } mentres Claude traballa: cortaríase. Agarda a que acabe, e repite :multiplexer.
multiplexer-failed = { $name } non se puido abrir: { $why }
multiplexer-updated = ferruxe actualizouse: péchao e ábreo antes de pasalo a un multiplexor
multiplexer-left = ferruxe segue aberto en { $name }. Para volver: { $command }
multiplexer-arrived = En { $name }. Se se corta: { $command }
multiplexer-nobody = ferruxe non chegou a abrirse aí
window-none = Claude non está aberto: ábrese con :claude
window-elsewhere = Claude está na xanela que abre «open» de [claude]: :claude ábrea
window-hidden = Claude está agochado: { $key } amósao
window-no-room = non hai sitio para deixala fixa: segue flotante ata que o haxa
window-one-pane = cun só panel non hai onde fixala: segue flotante
window-no-suspend = Ctrl-z suspendería a Claude Code e a caixa quedaría parada: non se lle envía
window-asks = ferruxe pregunta algo: { $key } para contestar
window-ended = Claude (rematado)
claude-not-started = non se puido abrir Claude Code: { $why }. ferruxe segue escoitando; :claude off apágao
claude-course-inside = Claude xa está aberto: escríbelle /ferruxe:cursillo
window-hide = agochar
window-hide-back = agochar e volver aos ficheiros
window-fix = fixar
window-files = ficheiros
window-enter = entrar
window-close = pechar
window-any-key = calquera tecla péchaa
window-working = Claude traballa
window-waiting = ● Claude agárdate
window-show = amosar
config-claude-toggle = toggle ten que ser unha soa tecla, con Ctrl ou Alt, ou de función. Non valen Ctrl-c, d, h, i, j, m, w, z nin [
config-claude-taken = { $keys } non se usará: comeza pola tecla que amosa e agocha a Claude, que se cambia con toggle en [claude]
config-claude-multiplexer = multiplexer xa non fai falta: Claude ábrese na súa propia caixa, dentro de ferruxe
claude-pick-title = Claude para ferruxe
claude-pick-haiku = rápido e lixeiro: dúbidas e buscas simples
claude-pick-sonnet = equilibrado: o curso e o día a día
claude-pick-opus = buscas e preguntas complicadas
claude-pick-own = O que xa uses en Claude Code
claude-pick-effort = Esforzo
claude-pick-help = j/k modelo · h/l esforzo · Enter
claude-pick-help-model = j/k modelo · Enter
claude-effort-low = baixo
claude-effort-medium = medio
claude-effort-high = alto
claude-effort-xhigh = moi alto
claude-effort-max = máximo
claude-effort-own = o que xa uses
claude-welcome = Claude Code axudarache co uso de ferruxe
claude-welcome-keys = Para ler o dito: Ctrl-o (q para saír). Máis teclas: pregúntalle
claude-welcome-course = Curso: /ferruxe:cursillo aquí, ou :claude curso en ferruxe
