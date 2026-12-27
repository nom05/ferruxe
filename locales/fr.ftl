### Français (à relire)

## ops

error-no-space = plus d'espace sur le disque
error-quota = quota de disque dépassé
error-access = permission refusée
error-not-permitted = opération non permise
error-not-found = n'existe pas
error-not-text = n'est pas du texte UTF-8
error-loop = liens symboliques en boucle
error-bad-data = son contenu n'est pas valide ou est incomplet
error-unknown = erreur inconnue
error-system = erreur { $n } du système
error-damaged-fs = le système de fichiers est endommagé
error-running = c'est un programme en cours d'exécution
error-bad-name = le système de fichiers n'admet pas ce nom
error-too-many-links = il a trop de liens
error-too-many-arguments = trop de fichiers pour une seule commande
error-no-exec = le système ne sait pas l'exécuter
error-no-memory = mémoire insuffisante
error-try-again = le système est occupé : réessayez
error-interrupted = interrompu
error-pipe = l'autre programme a cessé de lire
error-no-device = le périphérique n'est pas disponible
error-no-key = il est chiffré et la clé manque
error-network = le disque réseau ne répond pas
error-exists = existe déjà
error-read-only = le système de fichiers est en lecture seule
error-io = erreur de lecture ou d'écriture du disque
error-not-empty = le répertoire n'est pas vide
error-busy = est en cours d'utilisation
error-name-too-long = le nom est trop long
error-not-dir = n'est pas un répertoire
error-is-dir = est un répertoire
error-too-big = trop grand pour ce système de fichiers
error-other-fs = est sur un autre système de fichiers
error-too-many-open = trop de fichiers ouverts
error-unsupported = le système de fichiers ne le permet pas
error-internal = erreur interne
error-at = { $path } : { $why }
ops-nothing-touched = { $why } : rien n'a été modifié
ops-not-regular = n'est plus un fichier ordinaire
ops-socket = les sockets ne sont pas copiés
ops-unknown-type = type de fichier inconnu
ops-inside-itself = ne peut pas être placé dans lui-même
ops-holds-source = contient l'original : il n'est pas écrasé
ops-cannot-trash-old = impossible de mettre à la corbeille ce qui s'y trouvait : { $why }
ops-not-synced = écriture sur le disque non garantie : l'original est conservé
ops-changed-kept = modifié pendant la copie : l'original est conservé
ops-changed = modifié pendant la copie
ops-incomplete-kept = copie incomplète : l'original est conservé
ops-undeletable-kept = vous n'avez pas le droit de le supprimer : l'original est conservé en entier
ops-changed-partly-kept = modifié pendant la copie : ce qui n'a pas été copié est conservé
ops-already-in-trash = déjà dans la corbeille : D le supprime définitivement
ops-renamed-partly = renommé en partie seulement : u revient en arrière
ops-undone-partly = annulé en partie seulement
ops-cancelled = annulé
ops-not-moved = déplacement impossible
ops-gone = { $path } n'est plus là
ops-has-changed = { $path } a changé
ops-exists-again = { $path } existe de nouveau
ops-listed-twice = figure deux fois dans la liste
ops-same-target = est la destination de deux fichiers
ops-archive-read-only = une archive est en lecture seule : on copie, on ne déplace pas
ops-lost-xattrs =
    { $n ->
        [one] non conservé : les attributs étendus dans { $n } fichier
       *[other] non conservé : les attributs étendus dans { $n } fichiers
    }
ops-lost-acl =
    { $n ->
        [one] non conservé : la liste d'accès (ACL) dans { $n } fichier
       *[other] non conservé : la liste d'accès (ACL) dans { $n } fichiers
    }
ops-lost-owner =
    { $n ->
        [one] non conservé : le propriétaire dans { $n } fichier
       *[other] non conservé : le propriétaire dans { $n } fichiers
    }
ops-lost-mode =
    { $n ->
        [one] non conservé : les permissions dans { $n } fichier
       *[other] non conservé : les permissions dans { $n } fichiers
    }
ops-lost-date =
    { $n ->
        [one] non conservé : la date dans { $n } fichier
       *[other] non conservé : la date dans { $n } fichiers
    }

## jobs

job-copy =
    { $n ->
        [one] Copier { $n } fichier vers { $place }
       *[other] Copier { $n } fichiers vers { $place }
    }
    .doing = Copie
    .rest =
        { $n ->
            [one] { $n } fichier vers { $place }
           *[other] { $n } fichiers vers { $place }
        }
job-move =
    { $n ->
        [one] Déplacer { $n } fichier vers { $place }
       *[other] Déplacer { $n } fichiers vers { $place }
    }
    .doing = Déplacement
    .rest =
        { $n ->
            [one] { $n } fichier vers { $place }
           *[other] { $n } fichiers vers { $place }
        }
job-trash =
    { $n ->
        [one] Mettre { $n } fichier à la corbeille
       *[other] Mettre { $n } fichiers à la corbeille
    }
    .doing = Envoi
    .rest =
        { $n ->
            [one] { $n } fichier à la corbeille
           *[other] { $n } fichiers à la corbeille
        }
job-delete =
    { $n ->
        [one] Supprimer définitivement { $n } fichier
       *[other] Supprimer définitivement { $n } fichiers
    }
    .doing = Suppression
    .rest =
        { $n ->
            [one] { $n } fichier définitivement
           *[other] { $n } fichiers définitivement
        }
job-link =
    { $n ->
        [one] Lier { $n } fichier dans { $place }
       *[other] Lier { $n } fichiers dans { $place }
    }
job-rename = Renommer { $path }
job-rename-to = Renommer { $path } en { $name }
job-rename-many =
    { $n ->
        [one] Renommer { $n } fichier dans { $place }
       *[other] Renommer { $n } fichiers dans { $place }
    }
job-create = Créer { $path }
job-create-many =
    { $n ->
        [one] Créer { $n } élément
       *[other] Créer { $n } éléments
    }
job-chmod =
    { $n ->
        [one] Permissions de { $n } fichier modifiées
       *[other] Permissions de { $n } fichiers modifiées
    }
job-empty-trash = Vider la corbeille
done-copy =
    { $n ->
        [one] { $n } fichier copié
       *[other] { $n } fichiers copiés
    }
done-move =
    { $n ->
        [one] { $n } fichier déplacé
       *[other] { $n } fichiers déplacés
    }
done-link =
    { $n ->
        [one] { $n } fichier lié
       *[other] { $n } fichiers liés
    }
done-rename =
    { $n ->
        [one] { $n } fichier renommé
       *[other] { $n } fichiers renommés
    }
done-trash =
    { $n ->
        [one] { $n } fichier mis à la corbeille
       *[other] { $n } fichiers mis à la corbeille
    }
done-delete =
    { $n ->
        [one] { $n } fichier supprimé définitivement
       *[other] { $n } fichiers supprimés définitivement
    }
done-and-skipped = { $what }, { $n } sans changement
done-only-skipped =
    { $n ->
        [one] { $n } fichier sans changement
       *[other] { $n } fichiers sans changement
    }
done-cut = { $what } · p colle, u annule
done-undoable = { $what } · u annule
done-undone = annulé : { $what }
done-redone = rétabli : { $what }
done-cancelled = interrompu : { $what }
more-errors =
    { $n ->
        [one] { $what } (et { $n } autre erreur)
       *[other] { $what } (et { $n } autres erreurs)
    }
more-warnings =
    { $n ->
        [one] { $what } (et { $n } autre avertissement)
       *[other] { $what } (et { $n } autres avertissements)
    }
synced = { $path } : tout est écrit sur le disque, il peut être démonté
sync-failed = { $path } : tout n'a pas pu être écrit : { $why }
no-trash-there =
    { $n ->
        [one] pas de corbeille à cet endroit : { $n } fichier non supprimé · D supprime définitivement
       *[other] pas de corbeille à cet endroit : { $n } fichiers non supprimés · D supprime définitivement
    }

## questions

ask-delete-one = Supprimer « { $name } » définitivement ? C'est irréversible
ask-delete-many =
    { $n ->
        [one] Supprimer { $n } fichier définitivement ? C'est irréversible
       *[other] Supprimer { $n } fichiers définitivement ? C'est irréversible
    }
ask-empty-trash = Vider la corbeille ? Tout ce que contiennent { $path } et la corbeille de ce disque est supprimé définitivement. C'est irréversible
ask-empty-trash-inside = Vider les corbeilles qui sont dans { $limit } ? Tout leur contenu est supprimé définitivement. Celles du dehors ne sont pas touchées. C'est irréversible
ask-same-names = { $n } fichiers portent le même nom, comme « { $name } ». Les numéroter ?
ask-edit-again = { $why }. Modifier de nouveau la liste ?
ask-quit =
    { $n ->
        [one] Une opération est en cours. L'interrompre et quitter ?
       *[other] { $n } opérations sont en cours. Les interrompre et quitter ?
    }
confirm = Confirmer
confirm-yes = { $key } oui · autre touche, non
    .key = o
choice-overwrite = écraser
    .key = e
choice-skip = ignorer
    .key = i
choice-rename = renommer
    .key = r
choice-newest = plus récent
    .key = p
choice-merge = fusionner
    .key = f
choice-compare = comparer
    .key = c

## notices

nothing-done = rien n'a été fait
name-empty = le nom est vide
name-reserved = ce nom est réservé
name-slash = un nom ne peut pas contenir « / »
name-nul = un nom ne peut pas contenir d'octet nul
marked-hidden = le filtre cache des fichiers marqués : Esc les démarque
no-file = il n'y a aucun fichier
yanked =
    { $n ->
        [one] { $n } fichier dans le registre · p copie, P déplace
       *[other] { $n } fichiers dans le registre · p copie, P déplace
    }
still-cutting = découpe en cours : attendez la fin
nothing-to-put = rien à coller
register-empty = le registre { $name } est vide
no-link-to-trash = il est dans la corbeille : pas de lien
already-there = déjà dans ce répertoire
nothing-to-repeat = aucune opération à répéter
clipboard-path = dans le presse-papiers : { $path }
clipboard-paths =
    { $n ->
        [one] { $n } chemin dans le presse-papiers
       *[other] { $n } chemins dans le presse-papiers
    }
undo-busy = une opération est en cours : attendez ou interrompez-la avec Ctrl-w j
nothing-to-redo = rien à rétablir
nothing-to-undo = rien à annuler
conflicts-waiting = des conflits sont à résoudre : Ctrl-w j puis Entrée
no-jobs = aucune opération en cours
only-queued-move = seul ce qui est en attente peut être réordonné
no-errors = ni erreurs ni conflits
conflict-left = conflit non résolu : Ctrl-w j puis Entrée pour y revenir
choice-refused = cette option ne s'applique pas à ce conflit
bulk-missing = lignes manquantes : il y en a { $have } et il en faut { $want }
bulk-extra = lignes en trop : il y en a { $have } et il en faut { $want }
bulk-return = « { $name } » : contient un retour chariot
bulk-bad-name = « { $name } » : { $why }
bulk-repeated = « { $name } » est répété
bulk-exists = « { $name } » existe déjà
bulk-other-dir = « { $name } » : seul le nom peut changer ici, pas le répertoire
bulk-newline = « { $name } » contient un saut de ligne : renommez-le à part avec cw
bulk-nested = un répertoire et une partie de son contenu sont choisis : renommez-les séparément
bulk-cancelled = renommage abandonné : rien n'a été modifié
bulk-nothing = rien à renommer
compare-in-archive = le contenu d'une archive n'est pas comparé
compare-same = les deux panneaux sont dans le même répertoire
compare-in-list = pour comparer, quittez d'abord la liste avec gh
compare-cancelled = comparaison interrompue
compare-failed = comparer : { $why }
compare-equal = les deux répertoires sont identiques
compare-done = { $here } dans ce panneau et { $there } dans l'autre
compare-marked =
    { $n ->
        [one] { $n } différence marquée
       *[other] { $n } différences marquées
    }
compare-marked-cut = { $n } différences marquées : il y en a d'autres
editor-needs-terminal = l'éditeur a besoin du terminal : ouvrez-le avec Entrée
not-a-command = « { $text } » n'est pas une commande
mark-set = marque { $name } posée
no-last-find = aucun f ni F à répéter
mark-missing = la marque { $name } n'existe pas
mark-elsewhere = la marque { $name } est dans un autre répertoire
mark-not-listed = la marque { $name } n'est pas dans la liste
mark-file-gone = le fichier de la marque { $name } est absent
no-name-starts = aucun nom ne commence par « { $c } » dans ce sens
link-broken = le lien est rompu
not-openable = ce n'est pas un fichier ordinaire : il n'est pas ouvert
not-regular = ce n'est pas un fichier ordinaire
no-more-history = fin de l'historique
outside-limit = Hors de la limite, { $limit }. Elle est fixée par confine dans la configuration (,c)
outside-limit-file = { $why }. Rien n'a été modifié : { $path }
outside-limit-moved = Le panneau passe à la limite, { $limit } : il était dehors. Elle est fixée par confine dans la configuration (,c)
trash-outside = Il n'y a aucune corbeille dans la limite, { $limit } : rien n'a été vidé. Elle est fixée par confine dans la configuration (,c)
no-finder-in-archive = la recherche n'entre pas dans les archives
open-inside-with-enter = dans une archive, ouvrez-le avec Entrée
measuring = calcul de la taille de { $path }…
wrap-on = retour à la ligne activé
wrap-off = retour à la ligne désactivé
no-last-selection = aucune sélection précédente
read-only-copy = copie en lecture seule : vos modifications ne reviennent pas dans l'archive
config-reloaded = configuration rechargée
and-more = { $what } (et { $n } de plus)
file-gone = le fichier n'est plus là
archives-read-only = les archives sont en lecture seule
archives-no-commands = les archives sont en lecture seule : pas de commandes à l'intérieur
prompt-mkdir = créer un répertoire :
prompt-find = chercher :
bad-regex = « { $text } » n'est pas une expression régulière
command-loops = « { $name } » s'appelle elle-même sans fin
command-gone = « { $name } » n'existe plus
mark-not-here = la marque { $name } n'est pas ici
list-empty = { $title } : rien
list-find = chercher « { $text } »
list-compare = différences avec { $path }
list-count =
    { $n ->
        [one] { $n } fichier
       *[other] { $n } fichiers
    }
list-count-of = { $n } sur { $total }
list-count-unfinished = { $n } sur { $total }, inachevée
list-count-cut = { $n }, tronquée
list-no-files = { $what } : aucun fichier dans la sortie
list-not-files =
    { $n ->
        [one] { $n } ligne de la sortie ne mène à aucun fichier
       *[other] { $n } lignes de la sortie ne mènent à aucun fichier
    }
list-outside =
    { $n ->
        [one] { $n } fichier écarté : il est hors de la limite, { $limit }. Elle est fixée par confine dans la configuration (,c)
       *[other] { $n } fichiers écartés : ils sont hors de la limite, { $limit }. Elle est fixée par confine dans la configuration (,c)
    }
list-outside-too = { $what }. De plus, { $also }
list-only = cela ne sert que dans une liste
list-shows-hidden = une liste montre toujours les fichiers cachés
list-not-a-dir = une liste n'est pas un répertoire : on ne peut rien y mettre
list-dropped =
    { $n ->
        [one] { $n } fichier retiré de la liste, sans y toucher
       *[other] { $n } fichiers retirés de la liste, sans y toucher
    }
list-missing =
    { $n ->
        [one] { $path } n'existe plus : rien n'a été touché
       *[other] { $n } n'existent plus, dont { $path } : rien n'a été touché
    }
no-previous-dir = pas de répertoire précédent
needs-name = « { $name } » demande un nom
one-target = « { $name } » n'accepte qu'une destination
register-letter = un registre est une lettre
rename-many-editor = pour plusieurs fichiers, « rename » sans nom ouvre l'éditeur
rename-bad = « rename » demande un nom, sans « / »
usage-chmod = usage : chmod 755, ou chmod u+x,go-w
bad-mode = « { $text } » : permissions incorrectes
bad-sort = tri par « { $text } » impossible
bad-focus = « focus { $text } » : utilisez other, left ou right
usage-mark = usage : mark lettre [répertoire [fichier]]
list-marks = Marques
list-registers = Registres
list-messages = Messages
list-undo = Annulable
list-commands = Commandes
compare-no-args = « compare » compare les deux panneaux : sans argument
trash-unknown = « trash { $text } » n'existe pas : utilisez trash empty
empty-no-args = « empty » ne prend pas d'argument
does-nothing-yet = « { $name } » ne fait rien pour l'instant
busy-wait = une opération est en cours : attendez la fin
needs-number = « { $name } » demande un nombre
unknown-option = option inconnue : « { $name } »
no-search = rien à répéter : utilisez :search
search-not-found = « { $text } » introuvable
output-late = la sortie de « { $title } » arrive trop tard : ignorée

## commands

cmd-cd = changer de répertoire
cmd-multiplexer = passer dans tuios, zellij ou tmux
cmd-claude = laisser Claude voir le panneau, à côté
cmd-pwd = afficher le répertoire
cmd-mkdir = créer des répertoires
cmd-touch = créer des fichiers vides
cmd-copy = copier ailleurs
cmd-compare = comparer avec l'autre panneau
cmd-move = déplacer ailleurs
cmd-delete = mettre à la corbeille
cmd-rename = renommer
cmd-chmod = changer les permissions
cmd-sort = trier la liste
cmd-filter = filtrer la liste
cmd-search = chercher dans la liste
cmd-select = sélectionner
cmd-unselect = désélectionner
cmd-sync = y amener l'autre panneau
cmd-focus = changer de panneau
cmd-mark = poser une marque
cmd-marks = voir les marques
cmd-registers = voir les registres
cmd-tabnew = nouvel onglet
cmd-tabclose = fermer l'onglet
cmd-view = aperçu dans l'autre panneau
cmd-shell = ouvrir un shell
cmd-edit = modifier
cmd-file = ouvrir avec un programme
cmd-trash = voir ou vider la corbeille
cmd-empty = vider la corbeille
cmd-jobs = panneau des opérations
cmd-undolist = voir ce qui est annulable
cmd-messages = voir les messages
cmd-back = reculer dans l'historique
cmd-forward = avancer dans l'historique
cmd-set = changer une option
cmd-help = aide
cmd-reload = relire la configuration
cmd-q = fermer l'onglet ou quitter
cmd-qa = quitter
cmd-wq = enregistrer et quitter
cmd-x = enregistrer et quitter

## keys

key-down = descendre
key-up = monter
key-first-n = début ou position n
key-first = début
key-last-n = fin ou position n
key-last = fin
key-half-down = demi-page vers le bas
key-page-down = page suivante
key-page-up = page précédente
key-find-next = suivant qui commence par…
key-find-previous = précédent qui commence par…
key-find-again = répéter f/F
key-find-reverse = répéter f/F à l'envers
key-match-next = résultat suivant
key-match-previous = résultat précédent
key-go-mark = aller à la marque…
key-parent = répertoire parent
key-open = entrer ou ouvrir
key-scroll-top = curseur en haut
key-scroll-middle = curseur au milieu
key-scroll-bottom = curseur en bas
key-set-mark = poser la marque…
key-back = reculer dans l'historique
key-forward = avancer dans l'historique
key-cut = couper
key-copy = copier
key-delete-forever = supprimer définitivement
key-put = coller
key-put-move = déplacer ici
key-link-absolute = coller en lien absolu
key-link-relative = coller en lien relatif
key-visual = sélection visuelle
key-visual-again = reprendre la dernière sélection
key-toggle-mark = marquer ou démarquer
key-undo = annuler
key-redo = rétablir
key-repeat = répéter la dernière opération
key-rename = renommer
key-rename-end = renommer depuis la fin
key-rename-start = renommer depuis le début
key-rename-empty = renommer à partir de rien
key-rename-stem = renommer sans l'extension
key-hidden = afficher ou non les fichiers cachés
key-drop-entries = retirer de la liste
key-real-dir = aller au répertoire du fichier
key-parent-or-out = remonter, ou quitter la liste
key-filter = filtrer la liste
key-fuzzy = recherche approximative
key-command-line = ligne de commande
key-change-pane = changer de panneau
key-pane-left = panneau gauche
key-pane-right = panneau droit
key-pane-other = autre panneau
key-pane-jobs = panneau des opérations
key-window-focus = vers la fenêtre de Claude
key-window-place = fenêtre de Claude fixe ou flottante
key-shift = Maj
key-swap-panes = échanger les panneaux
key-one-pane = un seul panneau
key-two-panes = deux panneaux
key-split-left = séparateur vers la gauche
key-split-right = séparateur vers la droite
key-tab-new = nouvel onglet
key-tab-close = fermer l'onglet
key-tab-previous = onglet précédent
key-tab-next = onglet suivant
key-view-dual = vue à deux panneaux
key-view-miller = vue Miller
key-preview = afficher ou non l'aperçu
key-sync-other = ce répertoire dans l'autre panneau
key-sync-cursor = ouvrir dans l'autre panneau
key-sync-jump = ouvrir dans l'autre panneau et y aller
key-yank-path = copier le chemin du fichier
key-yank-dir = copier le chemin du répertoire
key-shell = shell ici
key-edit-beside = modifier à côté
key-edit-tab = modifier dans un onglet du multiplexeur
key-terminal = shell à côté ou, sans multiplexeur, nouveau terminal
key-terminal-tab = shell dans un onglet du multiplexeur
key-sort-menu = menu de tri
key-background = ouvrir en arrière-plan
key-dir-size = calculer la taille
key-edit-config = modifier la configuration
key-wrap = retour à la ligne dans l'aperçu
key-view-file = voir
key-edit-file = modifier
key-copy-other = copier vers l'autre panneau
key-move-other = déplacer vers l'autre panneau
key-make-dir = créer un répertoire
key-trash = mettre à la corbeille
key-quit-save = quitter en enregistrant l'état
key-quit-discard = quitter sans enregistrer
key-suspend = suspendre
key-visual-end = terminer la sélection
hint-register = choisir le registre
hint-register-add = ajouter au registre
hint-first-char = premier caractère du nom
hint-mark = marque
hint-cut-n = couper n fichiers
hint-copy-n = copier n fichiers
hint-delete-n = supprimer définitivement n fichiers
sort-name = nom
sort-iname = nom (Aa)
sort-ext = extension
sort-size = taille
sort-mtime = date
sort-original = ordre d'origine

## command line, keys and macros

ex-no-mark = il manque le nom de la marque
ex-no-number = il manque un nombre dans l'intervalle
ex-ambiguous = « { $text } » peut désigner plusieurs commandes
ex-no-command = il manque la commande
ex-no-shell-command = il manque la commande après !
shell-off = Les commandes shell sont désactivées. Pour les utiliser, mettez shell = true dans [behavior] (,c ouvre la configuration)
macro-typed = ce que vous avez tapé après la commande deviendrait du code : pour utiliser %a ainsi, mettez shell = true dans [behavior]
ex-trailing-backslash = barre oblique inverse en trop à la fin
ex-open-quote = un guillemet n'est pas fermé
key-unknown = touche inconnue « { $text } »
key-empty = le raccourci est vide
key-digit = un raccourci ne peut pas commencer par un chiffre de 1 à 9 : c'est un compteur
macro-lone-percent = un « % » isolé : utilisez %% pour l'écrire
macro-unknown = la macro %{ $c } n'existe pas : %% écrit un « % »
macro-shell-only = %m, %u et %i sont réservées aux commandes du shell
macro-many-in-word = plusieurs fichiers ne tiennent pas dans un seul mot
macro-piped = les macros ne sont pas développées si un tube alimente un interpréteur
macro-eval = les macros ne sont pas développées avec eval, let, [[ ou (( : ils évaluent les noms
macro-split-line = les macros ne sont pas développées dans une commande dont les lignes sont coupées par \
macro-comment = les macros ne sont pas développées dans un commentaire
macro-in-program = les macros ne sont pas développées dans un programme : passez-les en argument
macro-double-quotes = impossible de développer des macros avec "…" et $ : utilisez '…'
macro-backquotes = impossible de développer une macro entre ` ` : utilisez $( )
macro-heredoc = impossible de développer une macro avec <<
macro-case = impossible de développer une macro avec case dans $( )
macro-braces = impossible de développer une macro avec ${"{"} {"}"}
macro-ansi-quotes = impossible de développer une macro avec $' '
macro-arithmetic = impossible de développer une macro dans un calcul
macro-as-program = une macro ne peut pas faire partie du programme exécuté
macro-evaluator = ce programme réinterprète ses arguments : il n'accepte pas de macros
macro-index = les macros ne sont pas développées comme indice

## screen

too-small = Terminal trop petit : il faut { $width }×{ $height }
free-space = { $kind } · { $size } libres
mode-normal = NORMAL
mode-visual = VISUEL
mode-filter = FILTRE
mode-menu = MENU
mode-command = COMMANDE
mode-find = RECHERCHE
mode-insert = INSERTION
mode-question = QUESTION
mode-jobs = OPÉRATIONS
mode-comparing = COMPARAISON
mode-claude = CLAUDE
comparing = comparaison des contenus… Esc interrompt
loading = chargement…
selected =
    { $n ->
        [one] { $n } sélectionné
       *[other] { $n } sélectionnés
    }
marked =
    { $n ->
        [one] { $n } marqué
       *[other] { $n } marqués
    }
read-only-mark = lecture seule
empty = vide
all-filtered = rien ne passe le filtre
finder-hidden = avec cachés
finder-busy = recherche…
hints-more = { $title } · et { $n } de plus
sort-title = Tri { $arrow }
sort-help = Entrée choisit · r inverse
program-editor = éditeur
card-type = type
card-size = taille
card-mode = droits
card-date = date
card-target = cible
kind-fifo = tube
kind-socket = socket
kind-device = périphérique
kind-unknown = type inconnu
kind-broken-link = lien rompu
kind-big-archive = grosse archive : entrez-y pour la voir
kind-image = image
kind-binary = binaire
kind-empty-dir = répertoire vide
kind-empty-file = fichier vide
kind-not-file = n'est plus un fichier
viewer-slow = la visionneuse a mis trop de temps
archive-too-many = l'archive contient trop de membres
archive-not-one = ce n'est pas une archive
archive-damaged = l'archive est endommagée ou incomplète, ou ferruxe ne sait pas la lire
archive-password = elle est chiffrée avec un mot de passe, et ferruxe ne sait pas l'ouvrir
archive-method = ferruxe ne connaît pas cette méthode de compression
archive-memory = il faut trop de mémoire pour la décompresser
archive-dangling-link = lien vers un élément absent de l'archive
archive-changed = l'archive a changé
archive-not-file = ce n'est pas un fichier de l'archive

## operations panel and conflicts

jobs-title = Opérations
jobs-more = et { $n } de plus
state-queued = En attente
state-running = En cours
state-paused = En pause
state-waiting = Conflit
state-syncing = Au disque
state-done = Terminé
state-failed = En erreur
state-cancelled = Interrompu
jobs-to-resolve = { $n } à résoudre
jobs-errors =
    { $n ->
        [one] { $n } erreur
       *[other] { $n } erreurs
    }
jobs-syncing = copié, écriture sur le disque : ne le démontez pas
jobs-counting = { $done } · calcul
errors-help = j k parcourt · Esc revient
conflict-title = { $name } existe déjà
conflict-new = Nouveau :
conflict-old = Présent :
conflict-newer = plus récent
conflict-directory = répertoire
conflict-help = Majuscule : pour tous · Esc : décider plus tard

## program

usage =
    Usage : ferruxe [options] [répertoire] [répertoire2]

    Sans répertoire, reprend la session précédente.

      --config <fichier>       utiliser ce config.toml
      --cwd-file <fichier>     y écrire le dernier répertoire en quittant
      --choose-file <fichier>  y écrire le fichier ouvert, et quitter
      -h, --help               cette aide
      -V, --version            la version

    ferruxe import-vifmrc [chemin] [--write]
      Traduit un vifmrc. Sans --write, affiche seulement le résultat et le rapport.
    ferruxe mcp [--socket <socket>]
      Relie Claude Code à un ferruxe où l'on a tapé :claude on.
cli-unknown = option inconnue : { $text }
cli-needs-file = { $name } demande un fichier
cli-import-one = import-vifmrc n'accepte qu'un chemin
cli-import-options = import-vifmrc n'accepte que --config et --write
cli-write = --write est réservé à import-vifmrc
cli-mcp-options = mcp n'accepte que --socket
cli-socket = --socket est réservé à mcp
cli-two-dirs = deux répertoires au maximum
app-no-thread = impossible de créer un fil d'exécution : { $why }
app-cwd = répertoire courant : { $why }
app-state-damaged = état enregistré illisible, mis de côté en quittant : { $why }
state-content = son contenu est incompréhensible
app-state-unsaved = l'état n'a pas pu être enregistré : { $why }
app-paste-ignored = le texte collé est ignoré hors d'une saisie
app-clipboard = presse-papiers : { $why }
app-names = liste des noms : { $why }
app-terminal = terminal : { $why }
app-command-ended = la commande s'est terminée avec { $status }
app-named-ended = « { $title } » s'est terminé avec { $status }
app-program-ended = le programme s'est terminé avec { $status }
exit-code = le code { $n }
exit-signal = le signal { $n }
app-set-terminal = définissez $TERMINAL pour utiliser ,t hors d'un multiplexeur
app-not-found = { $name } est introuvable
press-a-key = Appuyez sur une touche pour revenir à ferruxe

## configuration

config-asked = Impossible d'utiliser le fichier de --config : { $what }
config-defaults = { $what }. Les valeurs par défaut sont utilisées
config-theme = impossible de lire le thème : { $why }
toml-twice = déjà défini plus haut
toml-equals = il y a un « = » en trop
toml-comma-extra = il y a une virgule en trop
toml-comma-missing = il manque une virgule
toml-no-value = il manque la valeur : on écrit « clé = valeur »
toml-quotes = il manque la valeur, ou c'est un texte sans guillemets
toml-escape = « \ » n'admet pas ce qui le suit : pour une barre, « \\ », ou mettez le texte entre guillemets simples
toml-unclosed = un crochet ou une accolade n'est pas fermé
toml-extra = il y a quelque chose en trop sur la ligne
toml-key = clé mal écrite : lettres, chiffres, « - » et « _ », ou entre guillemets
toml-number = nombre mal écrit
toml-boolean = seulement true ou false
toml-text = texte non fermé, ou avec un caractère non admis
toml-other = ce n'est pas du TOML valide
config-mark-path = une marque demande un chemin absolu
config-mark-letter = une marque est une seule lettre, a-z ou A-Z
config-key = raccourci « { $keys } » : { $why }
config-icon-type = « type » est dir, exe, reg ou link
config-icon = une icône est un seul caractère d'une colonne
config-icon-glob = le motif « { $glob } » n'est pas valide
config-miller = « miller » demande trois entiers positifs
config-theme-name = un thème est un nom, pas un chemin
config-time = « { $format } » n'est pas un format de date de strftime
config-rule = une règle demande « match » et « run »
config-color = une couleur s'écrit « #rrggbb »
config-unknown = « { $name } » n'existe pas ; admis : { $valid }
config-expects = « { $name } » attend { $what }
config-a-table = une table
config-a-list = une liste
config-a-text = un texte
config-a-boolean = true ou false
config-an-integer = un entier entre { $min } et { $max }
config-confine = « confine » : { $why }. Il faut le chemin absolu d'un répertoire qui existe : « readlink -f répertoire » l'écrit
config-confine-empty = la valeur est vide
config-confine-relative = « { $text } » n'est pas un chemin absolu
config-confine-dots = « { $text } » contient « .. »
config-confine-type = ce n'est pas un texte
config-confine-broken = avec cette erreur, on ne sait pas quelle limite est fixée : { $why }
config-confine-kept = La limite reste celle d'avant, { $limit }. { $what }
config-confine-none = Il n'y a toujours pas de limite. { $what }

## import-vifmrc

import-missing = Non traduit ({ $n }) :
import-changed = Traduit avec des changements ({ $n }) :
import-factory = Déjà ainsi par défaut ({ $n }) :
import-line = ligne { $n } : { $text }
import-header = Généré par ferruxe import-vifmrc.
import-overwrite = { $path } existe déjà. L'écraser ? [{ $key }/N]
import-yes = oui
import-dry = Rien n'a été écrit. Avec --write, c'est enregistré dans { $path }.
import-untouched = { $path } n'a pas été modifié.
import-written = { $path } écrit.
import-no-command = ferruxe n'a pas cette commande dans sa configuration
import-mark-file = la marque mène au répertoire, pas au fichier
import-mark-form = une marque est une lettre, a-z ou A-Z, et un chemin
import-no-theme = ferruxe n'a pas de thème de ce nom
import-condition = la condition ne peut pas être évaluée sans rien exécuter
import-in-unknown-if = dans un « if » dont la condition ne peut pas être évaluée
import-in-false-if = dans une branche de « if » qui n'est pas suivie sur cette machine
import-key-no-action = il manque ce que fait le raccourci
import-key-unknown = ferruxe ne connaît pas cette touche
import-key-same = le même raccourci par défaut
import-shell-off = ouvre un shell, désactivé par défaut : pour l’utiliser, mettez shell = true dans [behavior]
import-key-command = ferruxe ne comprend pas cette commande
import-key-keys = ferruxe ne connaît pas une de ces touches
import-command-empty = la commande n'a pas de définition
import-command-finder = c'est une recherche approximative : ferruxe a la sienne, sur « / »
import-command-replaced = une définition ultérieure du même nom la remplace
import-command-twice = définie deux fois : la dernière est gardée
import-command-wrong = ferruxe ne la comprend pas : { $why }
import-rule-empty = il manque les motifs ou le programme
import-rule-images = ferruxe affiche déjà les images : supprimez cette règle pour les voir
import-rule-all = ferruxe colore déjà le texte et affiche les images : cette règle masque cela
import-rule-mount = ferruxe ne monte ni archives ni systèmes distants
import-rule-status = %S n'existe pas : la sortie se lit avant de revenir
import-rule-mark = { $mark } est retiré : il est inutile
import-rule-absent = « { $name } » n'est pas installé : la règle reste inactive
import-syscalls = ferruxe copie et supprime par lui-même
import-sortnumbers = les noms sont triés avec les nombres dans l'ordre
import-smartcase = les recherches utilisent smartcase
import-links = entrer dans un lien ne résout pas sa cible
import-hlsearch = les résultats ne sont pas surlignés
import-runexec = Entrée n'exécute pas les fichiers
import-wildmenu = la ligne de commande complète dans une fenêtre
import-classify-empty = « classify » sans valeur
import-trashdir = ferruxe utilise la corbeille du bureau, celle de XDG
import-no-option = ferruxe n'a pas cette option
import-miller = il manque lsize, csize ou rsize
import-no-columns = aucune de ces colonnes n'existe dans ferruxe
import-column-widths = ferruxe décide de la largeur des colonnes
import-icon-unclear = incompréhensible
import-icon-regex = les expressions régulières ne conviennent pas aux icônes
import-icon-parent = ferruxe n'affiche pas l'entrée « .. »
import-icon-type = pas d'icônes pour ce type
import-icon-suffix = ferruxe n'ajoute pas de suffixe aux noms

# Claude
claude-dir-not-ours = le répertoire du socket ne vous appartient pas ou n'est pas un répertoire
claude-went = Claude : vers { $path }
claude-marked =
    { $n ->
        [0] Claude : marques retirées
        [one] Claude : { $n } fichier marqué
       *[other] Claude : { $n } fichiers marqués
    }
claude-listed =
    { $n ->
        [one] Claude : { $title }, { $n } fichier
       *[other] Claude : { $title }, { $n } fichiers
    }
claude-key-dropped = Claude vient de changer le panneau : touche ignorée
claude-practice = Claude : répertoire d'exercices, { $path }
claude-practice-kept = { $path } est conservé : il contient autre chose que les fichiers du cours
ask-claude = Laisser Claude voir ce qu'il y a à l'écran ? Les noms, tailles et dates qu'il consulte quittent cette machine vers Anthropic. Le contenu des fichiers, non. Il ne peut rien modifier ni ouvrir. Dans Claude Code, une ligne qui commence par « ! » exécute une commande de shell, même si ferruxe les a désactivées
claude-usage = usage : claude [course|on|off]
claude-missing = « claude » est introuvable : installez Claude Code et réessayez
claude-no-runtime = XDG_RUNTIME_DIR manque, et c'est là que ferruxe écouterait
claude-on = Claude peut se connecter. :claude off l'arrête
claude-off = Claude déconnecté
claude-not-on = Claude n'était pas connecté
claude-already = Claude est déjà connecté
claude-opened = ouverture de Claude Code…
claude-not-listening = Claude ne peut pas se connecter : { $why }
claude-not-opened = impossible d'ouvrir Claude Code avec { $name } : { $why }. ferruxe écoute toujours ; :claude off l'arrête
claude-path = Claude Code n'accepte pas ce chemin, qui n'est pas en UTF-8 : { $path }
claude-updated = ferruxe a été mis à jour : fermez-le et rouvrez-le pour utiliser Claude
config-claude-open = open doit contenir %s une fois, seul et sans guillemets : Claude Code y va
config-claude-model = model doit être un modèle de Claude Code, comme haiku, sonnet ou opus
beside-directories = les répertoires ne s'ouvrent pas dans l'éditeur
beside-silent = nvim ne répond pas : il attend peut-être une réponse de votre part
beside-failed = { $name } ne l'a pas ouvert : { $why }
fragile-copy = Si la connexion est coupée, cette copie sera interrompue. Pour l'éviter, annulez-la, tapez :multiplexer et relancez-la.
fragile-move = Si la connexion est coupée, ce déplacement sera interrompu. Pour l'éviter, annulez-le, tapez :multiplexer et relancez-le.
multiplexer-usage = tapez :multiplexer, ou avec l'un de ceux-ci : tuios, zellij ou tmux
multiplexer-choosing = avec --choose-file, ferruxe ne passe pas dans un multiplexeur
multiplexer-inside = ferruxe est déjà dans { $name }
multiplexer-missing = { $name } n'est pas installé
multiplexer-none = aucun n'est installé : tuios, zellij ou tmux
multiplexer-busy = Je ne peux pas passer dans { $name } avec des opérations en cours : elles seraient interrompues. Attendez leur fin ou annulez-les (Ctrl-w j et dd), puis répétez :multiplexer.
multiplexer-claude-busy = Je ne peux pas passer dans { $name } pendant que Claude travaille : il serait interrompu. Attendez qu'il ait fini, puis répétez :multiplexer.
multiplexer-failed = { $name } n'a pas pu s'ouvrir : { $why }
multiplexer-updated = ferruxe a été mis à jour : fermez-le et rouvrez-le avant de le passer dans un multiplexeur
multiplexer-left = ferruxe est toujours ouvert dans { $name }. Pour y revenir : { $command }
multiplexer-arrived = Dans { $name }. En cas de coupure : { $command }
multiplexer-nobody = ferruxe n'a pas pu s'y ouvrir
window-none = Claude n’est pas ouvert : :claude l’ouvre
window-elsewhere = Claude est dans la fenêtre que donne « open » de [claude] : :claude l’ouvre
window-hidden = Claude est caché : { $key } le montre
window-no-room = pas de place pour la fixer : elle flotte jusqu’à ce qu’il y en ait
window-one-pane = avec un seul panneau, nulle part où la fixer : elle reste flottante
window-no-suspend = Ctrl-z suspendrait Claude Code et figerait sa fenêtre : la touche n’est pas envoyée
window-asks = ferruxe pose une question : { $key } pour répondre
window-ended = Claude (terminé)
claude-not-started = impossible d’ouvrir Claude Code : { $why }. ferruxe écoute toujours ; :claude off l’arrête
claude-course-inside = Claude est déjà ouvert : écrivez-lui /ferruxe:cursillo
window-hide = cacher
window-hide-back = cacher et revenir aux fichiers
window-fix = fixer
window-files = fichiers
window-enter = entrer
window-close = fermer
window-any-key = n’importe quelle touche la ferme
window-working = Claude travaille
window-waiting = ● Claude vous attend
window-show = montrer
config-claude-toggle = toggle doit être une seule touche, avec Ctrl ou Alt, ou une touche de fonction. Ctrl-c, d, h, i, j, m, w, z et [ ne sont pas admises
config-claude-taken = { $keys } ne servira pas : elle commence par la touche qui montre et cache Claude, que toggle change dans [claude]
config-claude-multiplexer = multiplexer ne sert plus : Claude s’ouvre dans sa propre fenêtre, à l’intérieur de ferruxe
claude-pick-title = Claude pour ferruxe
claude-pick-haiku = rapide et léger : questions, recherches simples
claude-pick-sonnet = équilibré : le cours et l'usage quotidien
claude-pick-opus = recherches et questions compliquées
claude-pick-own = Celui que vous utilisez déjà dans Claude Code
claude-pick-effort = Effort
claude-pick-help = j/k modèle · h/l effort · Entrée
claude-pick-help-model = j/k modèle · Entrée
claude-effort-low = faible
claude-effort-medium = moyen
claude-effort-high = élevé
claude-effort-xhigh = très élevé
claude-effort-max = maximal
claude-effort-own = celui que vous utilisez déjà
claude-welcome = Claude Code vous aidera à utiliser ferruxe
claude-welcome-keys = Pour relire : Ctrl-o (q pour sortir). D'autres touches : demandez-lui
claude-welcome-course = Cours : /ferruxe:cursillo ici, ou :claude course dans ferruxe
