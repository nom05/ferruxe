# Temas

## Hacer un tema

1. Crea `~/.config/ferruxe/themes/mio.toml` con los colores que quieras cambiar.
   Los que falten se toman del tema de fábrica.
2. Pon su nombre en la configuración:

```toml
[ui]
theme = "mio"
```

Un ejemplo:

```toml
# themes/mio.toml
background = "#000000"
directory = "#87afff"
cursor_bg = "#5f5faf"
```

## Los colores

| Nombre | Dónde se usa |
| --- | --- |
| `background`, `text` | Fondo y texto |
| `secondary` | Texto secundario |
| `border`, `border_active` | Marco de los paneles y del panel activo |
| `bar` | Barra de estado |
| `cursor_bg`, `cursor_fg` | Fondo y texto del cursor |
| `selection` | Fondo de lo seleccionado |
| `directory`, `executable`, `link` | Directorios, ejecutables y enlaces |
| `media`, `archive` | Imágenes, vídeo y sonido; archivos comprimidos |
| `mode_normal`, `mode_visual`, `mode_search` | El modo, en la barra |
| `pending` | La orden a medias y las operaciones |
| `error` | Errores |

Se escriben como `"#5fafd7"`. Si la terminal no admite color verdadero, se usa el
más parecido de los 256.

## Sin colores

Con la variable `NO_COLOR`, ferruxe solo usa negrita, subrayado e inverso.
