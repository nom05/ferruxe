# Papelera y deshacer

## La papelera

`dd` y `<f8>` no borran: envían a la papelera del escritorio, la misma que usan
otros programas. Cada disco tiene la suya, así que es instantáneo.

- `p` devuelve lo último que cortaste, en el directorio en que estés.
- `:trash` abre la papelera. Para sacar algo de ella, cógelo con `yy`, ve a donde
  lo quieras y pulsa `P`.
- `D` borra para siempre, también dentro de la papelera. Pide confirmación.
- `:trash empty`, o `:empty`, la vacía. Pide confirmación y no se puede deshacer.

Si en un disco no se puede crear la papelera, ferruxe pregunta antes de borrar.

## Prescindir de la papelera

```toml
[behavior]
trash = false
```

Así, `d` pregunta y borra para siempre. Lo que se sobrescribe al copiar va a la
papelera en cualquier caso.

## Deshacer

`u` deshace y `<c-r>` rehace, hasta 100 pasos. `:undolist` enseña lo que se puede
deshacer.

| Operación | ¿Se deshace? |
| --- | --- |
| Copiar | Sí: lo copiado va a la papelera |
| Mover y renombrar | Sí |
| Enviar a la papelera | Sí |
| Crear ficheros, directorios y enlaces | Sí |
| Sobrescribir | Sí: vuelve lo que había |
| Cambiar permisos | No |
| Borrar con `D` y vaciar la papelera | No |

Antes de deshacer se comprueba que todo sigue como quedó. Si algo ha cambiado, se
avisa y no se toca nada. La lista de pasos no se guarda al salir.
