# language: es
Característica: Portadas en Libro 3D
  Esquema del escenario: Abrir un libro de texto sin portada
    Dado un libro sin imagen titulado «<título>»
    Cuando lo abro en Libro 3D
    Entonces veo el título grande arriba, un fondo liso y una figura geométrica debajo
    Y la tapa conserva el diseño de la biblioteca
    Cuando paso la tapa o busco el primer párrafo
    Entonces puedo leer el comienzo completo del libro

    Ejemplos:
      | título |
      | Meditaciones |
      | El libro de los caminos que atraviesan las montañas y llegan al mar |

  Escenario: Abrir un libro con portada incrustada
    Dado un libro de texto con una imagen de portada
    Cuando lo abro en Libro 3D
    Entonces veo la imagen original antes de la primera página

  Escenario: Leer un EPUB convertido desde PDF
    Dado un EPUB con una ruta temporal como título interno
    Cuando leo el primer capítulo
    Entonces el encabezado no muestra la ruta temporal
