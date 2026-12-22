# language: es
Característica: Usar OmniBook en una ventana de escritorio

  Esquema del escenario: Añadir el primer libro sin solapar la barra lateral
    Dado que aún no tengo libros y la ventana mide <ancho> por <alto>
    Entonces puedo importar una carpeta desde la barra lateral sin texto encima
    Y la acción principal para importar libros está centrada junto a la explicación

    Ejemplos:
      | ancho | alto |
      | 760   | 520  |
      | 1240  | 820  |

  Esquema del escenario: Recuperar la biblioteca después de una búsqueda sin resultados
    Cuando busco <búsqueda sin resultados> en la biblioteca
    Entonces puedo borrar la búsqueda desde el mensaje
    Y vuelvo a ver los libros en la estantería

    Ejemplos:
      | búsqueda sin resultados |
      | Andes                   |

  Esquema del escenario: Previsualizar el tamaño desde Configuración
    Cuando cambio la letra a <puntos> puntos en la ventana de escritorio
    Entonces la muestra del lector refleja ese tamaño antes de abrir el libro
    Y sigo teniendo acceso a los cuatro temas y los formatos compatibles

    Ejemplos:
      | puntos |
      | 17     |
      | 34     |

  Esquema del escenario: Leer una portada sin que la cinta tape el título
    Dado que tengo empezado <libro de la estantería>
    Entonces el porcentaje de avance deja el título de la portada completamente visible

    Ejemplos:
      | libro de la estantería             |
      | Cartografía de las islas del Paraná |
