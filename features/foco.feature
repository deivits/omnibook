# language: es
Característica: Leer sin distracciones
  Esquema del escenario: Ocultar los controles y volver al libro
    Dado que leo en la vista <vista> con el panel lateral abierto
    Cuando pulso F11
    Entonces solo queda el libro sin la barra, el panel, los avisos ni la navegación
    Cuando pulso Esc o F11
    Entonces recupero los controles sin volver a la biblioteca

    Ejemplos:
      | vista    | navegación         |
      | Texto    | Siguiente capítulo |
      | Libro 3D | Siguiente página   |
      | Páginas  | Siguiente          |

  Escenario: Barra de lectura compacta
    Cuando abro un libro
    Entonces veo el logo de OmniBook, Vista, Buscar y Foco sin la ruta ni el botón Ir
