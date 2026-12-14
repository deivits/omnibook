# language: es
Característica: Orientarse entre la biblioteca y el lector
  Esquema del escenario: Una sola fila de controles
    Dado que leo con una ventana de <ancho> puntos de ancho
    Entonces OmniBook, el título y los controles están alineados y separados
    Y el título se centra sobre el libro cuando hay espacio
    Cuando pulso el logo de OmniBook
    Entonces vuelvo a la biblioteca y el logo conserva su posición

    Ejemplos:
      | ancho |
      | 1878  |
      | 1240  |
      | 760   |
