# language: es
Característica: Organizar la biblioteca y retomar la lectura

  Esquema del escenario: Orientarse en la pantalla de inicio
    Dado que abro la aplicación en una pantalla de <ancho> por <alto> puntos
    Entonces veo los cinco destinos completos sobre la barra del sistema
    Y al cambiar de sección desaparece la búsqueda de la biblioteca
    Y desde Ajustes puedo consultar Estadísticas y regresar

    Ejemplos:
      | ancho | alto |
      | 320   | 640  |
      | 390   | 844  |
      | 844   | 390  |

  Esquema del escenario: Empezar con una biblioteca vacía
    Dado que todavía no importé libros
    Entonces encuentro <acción> sin una búsqueda vacía
    Y cada sección vacía explica cómo empezar y me lleva a la biblioteca

    Ejemplos:
      | acción          |
      | Importar libros |

  Esquema del escenario: Recuperar libros ocultos por un filtro
    Dado que tengo libros de dos colecciones y una lectura al <progreso>
    Cuando busco <consulta> sin resultados puedo borrar la búsqueda
    Y después de elegir <colección> puedo volver a ver todos los libros

    Ejemplos:
      | progreso | consulta  | colección |
      | 40%      | desierto  | Ensayos   |

  Esquema del escenario: Filtrar las notas e ir a un fragmento
    Dado que guardé una cita que dice <nota>
    Cuando el filtro <filtro> no tiene resultados puedo volver a todas las notas
    Y al tocar el texto de la nota vuelvo al libro

    Ejemplos:
      | nota                  | filtro   |
      | Revisar el mapa azul. | Concepto |

  Esquema del escenario: Cambiar el aspecto y previsualizar el tamaño
    Dado que estoy en Ajustes con el tema <tema>
    Cuando aumento la letra veo el tamaño y una muestra de lectura
    Entonces puedo consultar los formatos tocando el detalle

    Ejemplos:
      | tema      |
      | Papel     |
      | Sepia     |
      | Obsidiana |
      | Bosque    |

  Esquema del escenario: Elegir si quitar un libro con datos de lectura
    Dado que tengo un libro con una nota
    Cuando toco Más veo qué voy a perder y que se conserva el archivo
    Entonces al cancelar se cierra la ficha y conservo el libro y su nota
    Y solo al abrir de nuevo la ficha y confirmar <acción final> se retira

    Ejemplos:
      | acción final |
      | Quitar libro |

  Esquema del escenario: Proteger una anotación de estudio
    Cuando toco <acción de estudio> en el panel de estudio
    Entonces puedo cancelar, cerrar la confirmación y mantener la anotación
    Y solo al confirmar se borra la anotación elegida

    Ejemplos:
      | acción de estudio |
      | Eliminar          |
      | Quitar            |

  Esquema del escenario: Leer un aviso extenso sin perder la navegación
    Dado que aparece un aviso de <tipo> sobre la biblioteca
    Entonces veo su texto y puedo descartarlo con <control> sin salir

    Ejemplos:
      | tipo        | control |
      | error       | Cerrar  |
      | información | Cerrar  |
      | advertencia | Ocultar |

  Esquema del escenario: Recibir una respuesta al importar un archivo
    Dado que agrego un documento desde el dispositivo
    Cuando se completa la importación de <archivo>
    Entonces recibo el mensaje <respuesta> y la biblioteca queda con <libros> libros

    Ejemplos:
      | archivo     | respuesta                                     | libros |
      | Costa.txt   | Se agregó un libro a la biblioteca.           | 1      |
      | Notas.xyz   | No se encontraron archivos compatibles.       | 0      |

  Esquema del escenario: Recuperarme de una apertura fallida
    Cuando intento abrir un libro que ya no está disponible
    Entonces veo el motivo y la acción <regresar> me lleva a la biblioteca

    Ejemplos:
      | regresar               |
      | Volver a la biblioteca |

  Esquema del escenario: Encontrar un libro sin escribir las tildes
    Dado un libro de autor <autor>
    Cuando escribo <texto buscado> en la búsqueda de la biblioteca
    Entonces solo aparece el libro de ese autor y puedo volver a la lista completa

    Ejemplos:
      | autor          | texto buscado |
      | Martín López   | martin lopez  |
      | Vera Luna      | VERA          |

  Esquema del escenario: Retomar un libro con el teléfono horizontal
    Dado que estoy en una pantalla horizontal de <ancho horizontal> por <alto horizontal>
    Entonces puedo tocar Continuar sin desplazar la pantalla
    Y puedo buscar e importar

    Ejemplos:
      | ancho horizontal | alto horizontal |
      | 844              | 390             |
      | 720              | 360             |

  Esquema del escenario: Alinear las portadas de un estante
    Dado que la biblioteca tiene dos libros por empezar
    Entonces las portadas de <libro> y <otro> arrancan a la misma altura

    Ejemplos:
      | libro   | otro    |
      | El faro | Costas  |

  Esquema del escenario: Volver al párrafo de una nota guardada
    Dado que una nota guarda la posición del párrafo <párrafo> en un capítulo largo
    Cuando toco la nota en el cuaderno
    Entonces el lector muestra el párrafo anotado sin tener que buscarlo

    Ejemplos:
      | párrafo |
      | 26      |

  Esquema del escenario: Distinguir un duplicado de una nueva importación
    Dado que ya tengo <nombre> en la biblioteca
    Cuando importo ese archivo otra vez
    Entonces recibo <aviso> y conservo un solo ejemplar

    Ejemplos:
      | nombre   | aviso                                  |
      | Río.txt  | El libro ya estaba en tu biblioteca.   |

  Esquema del escenario: Importar el primer libro con el teléfono acostado
    Dado que todavía no tengo libros y mi pantalla mide <ancho apaisado> por <alto apaisado>
    Entonces veo el botón de importar sin tener que desplazar la ilustración

    Ejemplos:
      | ancho apaisado | alto apaisado |
      | 844            | 390           |
      | 720            | 360           |

  Esquema del escenario: Reconocer la barra que cambia la letra
    Dado que el tema activo es <aspecto>
    Cuando abro Ajustes veo una guía continua que contrasta con el fondo de la muestra

    Ejemplos:
      | aspecto   |
      | Papel     |
      | Sepia     |
      | Obsidiana |
      | Bosque    |

  Esquema del escenario: No sugerir gestos que no tienen destino
    Dado que abro <sección sin datos> sin elementos guardados
    Entonces se explica cómo crear el primero en vez de indicarme que toque uno existente

    Ejemplos:
      | sección sin datos |
      | Marcadores        |
      | Notas             |

  Esquema del escenario: Consultar las opciones de un libro con título largo
    Dado que estoy leyendo <libro con título largo>
    Cuando toco Más veo el título completo, el autor, el formato y el avance
    Entonces puedo abrirlo sin confundir la lectura con la acción de quitarlo de la biblioteca

    Ejemplos:
      | libro con título largo                                                  |
      | El faro y la isla del desembarcadero al final del mundo                  |

  Esquema del escenario: Seguir leyendo en una pantalla ancha
    Dado que tengo un libro empezado en una ventana táctil de <ancho de ficha> puntos
    Entonces la portada y el progreso quedan junto al botón Continuar
    Y el botón mantiene un tamaño proporcionado al texto

    Ejemplos:
      | ancho de ficha |
      | 720            |
      | 1024           |

  Esquema del escenario: Distinguir la posición del selector de letra
    Cuando abro Ajustes en <ancho del ajuste> puntos
    Entonces el indicador fino de la barra deja ver la guía y el tamaño elegido
    Y puedo tocar por encima de la línea para cambiar la letra

    Ejemplos:
      | ancho del ajuste |
      | 320              |
      | 390              |
