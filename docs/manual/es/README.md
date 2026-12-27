# Manual de ferruxe

ferruxe es un gestor de ficheros para la terminal con la gramática de vifm.
Este manual está también [en inglés](../en/README.md).

Las teclas se escriben como en Vim: `<c-w>` es Ctrl y w, `<a-i>` es Alt e i, y
`<cr>` es Intro.

## Empezar

- [Instalación](install.md)
- [Primeros pasos](first-steps.md)
- [Venir de vifm](from-vifm.md)

## Uso diario

- [Gramática y teclas](grammar.md)
- [Paneles, vistas y pestañas](panes.md)
- [Copiar, mover y renombrar](operations.md)
- [Papelera y deshacer](trash.md)
- [Conflictos](conflicts.md)
- [Buscador difuso](finder.md)
- [Listas](lists.md)

## Más allá

- [Línea de órdenes y macros](command-line.md)
- [Archivos comprimidos](archives.md)
- [Comparar directorios](compare.md)
- [Claude al lado](claude.md)
- [Al lado y en un multiplexor](multiplexer.md)

## Referencia

- [Configuración](configuration.md)
- [Temas](themes.md)
- [Solución de problemas](troubleshooting.md)

## Lo que ferruxe no hace

- No funciona en Windows ni en macOS: solo en Linux.
- No se conecta a servidores (SFTP, FTP). Sí entra en lo que ya esté montado.
- No escribe dentro de los archivos comprimidos ni abre `7z`, `rar` o `iso`.
- No usa el ratón.
- No tiene complementos: se amplía con órdenes, atajos y reglas.
- No ejecuta el `vifmrc`: lo traduce una vez.
