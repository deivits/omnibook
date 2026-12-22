# language: es
Característica: Leer sin teclado y sin perder el lugar

  Esquema del escenario: Volver de Foco con una mano
    Dado que leo en <vista> en una pantalla de <ancho> por <alto> puntos
    Cuando toco Foco desaparecen la barra y la navegación
    Y al tocar el centro recupero los controles en la misma página

    Ejemplos:
      | vista    | ancho | alto |
      | Texto    | 320   | 640  |
      | Libro 3D | 390   | 844  |
      | Páginas  | 412   | 820  |
      | Texto    | 844   | 390  |

  Esquema del escenario: Leer un capítulo de texto en una pantalla pequeña
    Dado que el documento ya incluye el título del capítulo
    Entonces el título aparece una sola vez y los párrafos tienen el mismo margen izquierdo
    Y puedo avanzar y retroceder sin salir de la pantalla de <ancho> puntos

    Ejemplos:
      | ancho |
      | 320   |
      | 390   |

  Esquema del escenario: Consultar el índice, el cuaderno o los recientes
    Dado que leo en una pantalla de <teléfono> puntos de ancho
    Cuando abro Índice encuentro Contenido, Estudio y Recientes sin una franja de texto detrás
    Entonces puedo volver al mismo capítulo o saltar a otro
    Y Atrás cierra primero el panel

    Ejemplos:
      | teléfono |
      | 320      |
      | 412      |

  Esquema del escenario: Buscar en el libro sin perder los controles
    Dado que busco <consulta> en Vista
    Entonces la búsqueda muestra <resultado> y permite cerrarla sin desplazarme a los lados
    Y puedo ir a la segunda coincidencia si la hay

    Ejemplos:
      | consulta   | resultado        |
      | mapa       | 1 de 2            |
      | montañas   | Sin coincidencias |

  Esquema del escenario: Ajustar la presentación del libro
    Cuando abro Vista encuentro las herramientas de lectura y el tamaño actual
    Y al cambiar la letra de <inicial> a <final> el panel indica el nuevo tamaño
    Entonces puedo elegir Libro 3D y volver a Texto

    Ejemplos:
      | inicial | final |
      | 17 pt   | 19 pt |

  Esquema del escenario: Pasar las páginas de un documento
    Dado que veo la primera de tres páginas
    Cuando pulso <avanzar> veo la segunda y puedo volver con <volver>
    Entonces puedo restablecer el zoom y ajustar la imagen al ancho

    Ejemplos:
      | avanzar   | volver   |
      | Siguiente | Anterior |

  Esquema del escenario: Leer Libro 3D de a una página en vertical
    Dado que abro Libro 3D con <letra> puntos de letra en un teléfono de <pantalla> puntos
    Cuando paso la portada veo una página y puedo avanzar de una en una
    Entonces el texto, los controles y el número de página caben completos
    Y al rotar el teléfono vuelvo a ver la página que estaba leyendo

    Ejemplos:
      | pantalla | letra |
      | 320      | 17    |
      | 390      | 26    |

  Esquema del escenario: Mantener los colores del libro al navegar
    Dado que elegí el tema <tema de lectura>
    Cuando abro el índice de un libro con números en los títulos
    Entonces veo un solo número de capítulo y los botones conservan el tema
    Y el contraste de las etiquetas supera 4,5 a 1

    Ejemplos:
      | tema de lectura |
      | Papel           |
      | Sepia           |
      | Obsidiana       |
      | Bosque          |

  Esquema del escenario: Conservar la lectura al entrar en Libro 3D
    Dado que ya llegué a <capítulo leído> en modo Texto
    Cuando cambio a Libro 3D sigo en ese capítulo
    Y si cambio la letra o la orientación veo el mismo fragmento sin cortar las líneas

    Ejemplos:
      | capítulo leído |
      | El regreso     |

  Esquema del escenario: Seleccionar una página sin confundir su nombre
    Dado que el documento tiene páginas sin numeración en sus etiquetas
    Cuando abro Índice puedo distinguir y elegir <destino>
    Entonces vuelvo a la página correcta sin el panel abierto

    Ejemplos:
      | destino  |
      | Página 2 |
      | Página 3 |

  Esquema del escenario: Guardar una nota con la mano
    Cuando escribo <borrador> y elijo una etiqueta
    Entonces puedo guardar, ver la confirmación y editar la nota
    Y cancelar una edición conserva el texto inicial

    Ejemplos:
      | borrador                |
      | ¿De quién era el mapa?  |

  Esquema del escenario: Proteger el marcador de la página actual
    Dado que guardé un marcador desde Vista
    Cuando toco <botón marcado> y luego Atrás
    Entonces conservo el marcador y sigo en el mismo capítulo

    Ejemplos:
      | botón marcado   |
      | Quitar marcador |

  Esquema del escenario: Empezar a escribir con el teléfono horizontal
    Dado que estoy en una pantalla de <ancho del menú> por <alto del menú>
    Entonces Vista permite crear una nota y guardar un marcador sin desplazamiento
    Y cuando elijo Nueva nota encuentro el campo de escritura y la acción Guardar

    Ejemplos:
      | ancho del menú | alto del menú |
      | 844            | 390           |
      | 720            | 360           |

  Esquema del escenario: Retomar una nota después de consultar el capítulo
    Dado que empecé a escribir <texto pendiente> y volví al libro
    Cuando abro Vista puedo seguir escribiendo sin perder el borrador
    Entonces guardo una sola nota en su capítulo de origen

    Ejemplos:
      | texto pendiente       |
      | Comparar con el mapa. |

  Esquema del escenario: Guardar el lugar de lectura con un toque
    Cuando guardo un marcador desde Vista
    Entonces veo <confirmación de marcador> sin tener que abrir el índice
    Y al cerrar el aviso sigo en la misma página

    Ejemplos:
      | confirmación de marcador |
      | Marcador guardado.       |

  Esquema del escenario: Corregir un salto de página
    Dado que leo un documento de tres páginas en <ancho de página> por <alto de página>
    Cuando escribo <número incorrecto> y toco Ir
    Entonces veo el intervalo permitido sin perder mi página
    Y al corregir el número puedo saltar a la página 3

    Ejemplos:
      | ancho de página | alto de página | número incorrecto |
      | 320             | 640            | 99                |
      | 844             | 390            | 0                 |
      | 720             | 360            | hola              |

  Esquema del escenario: Ampliar desde el ancho de lectura
    Dado que el ancho de la imagen original es de <píxeles> píxeles
    Cuando pulso el signo más en Vista
    Entonces la imagen mide el 115 % del ancho inicial y puedo leer el margen izquierdo
    Y al tocar el porcentaje recupero el ancho inicial

    Ejemplos:
      | píxeles |
      | 900     |
      | 120     |

  Esquema del escenario: Distinguir el formato en el índice
    Dado que abrí un libro en formato <tipo>
    Cuando abro el índice
    Entonces el nombre del formato se muestra una sola vez

    Ejemplos:
      | tipo |
      | PDF  |

  Esquema del escenario: Saber que un cambio no se pudo guardar en el dispositivo
    Dado que el almacenamiento de la aplicación no admite escritura
    Cuando intento guardar <cambio>
    Entonces veo una advertencia en vez de una confirmación de guardado
    Y puedo cerrar la advertencia sin perder el cambio en esta sesión

    Ejemplos:
      | cambio    |
      | nota      |
      | marcador  |

  Esquema del escenario: Abrir una portada de Libro 3D en horizontal
    Cuando giro mi teléfono de <ancho de portada> por <alto de portada>
    Entonces la tapa conserva su forma vertical
    Y puedo abrir el libro, leer la primera página y volver a la portada

    Ejemplos:
      | ancho de portada | alto de portada |
      | 844              | 390             |
      | 720              | 360             |
