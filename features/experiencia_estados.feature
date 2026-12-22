# language: es
Característica: Acceder a los controles durante la carga y recuperarse de un error

  Esquema del escenario: Usar la aplicación táctil en una tableta Android
    Dado que mi pantalla Android mide <ancho táctil> por <alto táctil>
    Entonces la biblioteca ofrece los destinos táctiles fuera de las barras del sistema
    Y al abrir un libro y entrar en Foco puedo volver a los controles con un toque

    Ejemplos:
      | ancho táctil | alto táctil |
      | 800          | 1280        |
      | 1024         | 720         |
      | 1200         | 600         |

  Esquema del escenario: Volver mientras no hay libro disponible
    Dado que aún no hay ningún libro que pueda consultar
    Entonces veo <salida> en lugar de un índice inactivo
    Y puedo volver a mi biblioteca

    Ejemplos:
      | salida                 |
      | Volver a la biblioteca |

  Esquema del escenario: Recuperarse si falta una página
    Dado que una página del documento no se puede mostrar
    Entonces veo el número de página sin una ruta del dispositivo
    Cuando pulso <alternativa> puedo seguir leyendo sin abandonar el libro

    Ejemplos:
      | alternativa |
      | Reintentar  |
      | Ver texto   |

  Esquema del escenario: Error de una página en Libro 3D
    Cuando no se pudo mostrar la primera página del libro
    Entonces la página explica <aviso en 3D> y me indica dónde reintentar

    Ejemplos:
      | aviso en 3D                       |
      | No se pudo mostrar la página 1.   |

  Esquema del escenario: Ver más documento en horizontal
    Cuando abro Páginas en horizontal en <ancho horizontal> por <alto horizontal>
    Entonces los controles de página y de zoom están en la misma fila
    Y puedo ampliar el documento sin que la imagen quede bajo los botones

    Ejemplos:
      | ancho horizontal | alto horizontal |
      | 720              | 360             |
      | 844              | 390             |

  Esquema del escenario: Mover el selector de página sin precisión de ratón
    Cuando toco la barra de la página a <distancia> puntos de la línea
    Entonces avanzo hasta la segunda página

    Ejemplos:
      | distancia |
      | 19        |
      | -19       |

  Esquema del escenario: Alinear los avisos breves con su acción
    Cuando la app me muestra <mensaje breve>
    Entonces el texto está a la altura del botón Cerrar

    Ejemplos:
      | mensaje breve     |
      | Nota guardada.    |

  Esquema del escenario: Aclarar una importación sin espacio para guardar
    Cuando agrego <archivo local> y no puedo escribir el catálogo
    Entonces recibo un aviso de que el cambio solo queda en la sesión
    Y no aparece un mensaje de éxito al cerrar el aviso

    Ejemplos:
      | archivo local |
      | La isla.txt   |

  Esquema del escenario: Leer en Foco con la barra de navegación de Android
    Dado un teléfono horizontal de <ancho en foco> por <alto en foco> puntos con barras de 28 y 48
    Cuando paso de la portada a la primera hoja y activo Foco
    Entonces veo el número de la hoja por encima de la barra inferior
    Y puedo recuperar los controles sin avanzar de página

    Ejemplos:
      | ancho en foco | alto en foco |
      | 640           | 320          |
      | 720           | 360          |

  Esquema del escenario: Guardar una nota en una pantalla baja
    Dado un teléfono de <ancho de editor> por <alto de editor> puntos con barras de 28 y 48
    Cuando escribo una nota en horizontal
    Entonces puedo volver al libro o cambiar de pestaña desde la cabecera
    Y puedo guardar lo escrito sin desplazar el formulario

    Ejemplos:
      | ancho de editor | alto de editor |
      | 640             | 320            |
      | 720             | 360            |

  Esquema del escenario: Decidir sobre un libro en una pantalla baja
    Dado un teléfono de <ancho de opciones> por <alto de opciones> puntos con barras de 28 y 48
    Cuando abro Más en un libro con título y autor largos
    Entonces veo la advertencia y las opciones Abrir libro, Cancelar y Quitar libro al mismo tiempo
    Y leo el título con el espaciado natural de las palabras
    Y cancelar deja el libro en mi biblioteca

    Ejemplos:
      | ancho de opciones | alto de opciones |
      | 640               | 320              |
      | 720               | 360              |

  Esquema del escenario: Aprovechar el ancho de la pantalla durante la lectura
    Dado un teléfono de <ancho de hoja> por <alto de hoja> puntos con barras de 28 y 48
    Cuando paso de la portada al primer capítulo en Libro 3D
    Entonces veo el título y el primer párrafo juntos
    Y puedo pasar y volver de página con los botones a los lados del libro

    Ejemplos:
      | ancho de hoja | alto de hoja |
      | 640           | 320          |
      | 720           | 360          |

  Esquema del escenario: Actuar sobre una lista vacía en horizontal
    Dado un teléfono de 640 por 320 puntos con barras de 28 y 48
    Cuando veo <lista vacía>
    Entonces el botón <acción visible> se ve completo y queda encima de la barra de navegación

    Ejemplos:
      | lista vacía  | acción visible   |
      | biblioteca   | Importar libros  |
      | búsqueda     | Borrar búsqueda  |
      | notas        | Ver todas        |
