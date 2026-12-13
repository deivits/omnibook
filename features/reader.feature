# language: es
Característica: Lectura universal de los 20 formatos de libros y documentos en OmniBook
  Como lector de libros digitales y documentos
  Quiero abrir cualquiera de los 20 formatos soportados, buscar texto y visualizar páginas fijas
  Para leer toda mi biblioteca desde una sola aplicación sin conversiones manuales

  Escenario: Apertura de formatos de texto y flujo continuo (reflow)
    Dado un archivo válido en cualquiera de los formatos EPUB, FB2, MOBI, AZW, AZW3, KFX, PDB, LIT, HTML, HTM, TXT, RTF, DOC, DOCX, ODT o XPS
    Cuando abro el libro con OmniBook
    Entonces el sistema detecta el formato exacto
    Y extrae el título, los metadatos disponibles y los capítulos legibles en modo de texto continuo

  Escenario: Apertura y renderizado de documentos visuales y cómics
    Dado un archivo válido en formato PDF, DjVu, CBZ o CBR
    Cuando abro el documento y solicito renderizar la primera página visual
    Entonces obtengo una imagen RGBA con dimensiones mayores a cero
    Y conservo las referencias a todas las páginas del documento

  Escenario: Búsqueda de texto a través de múltiples capítulos
    Dado un libro abierto con varios capítulos que contienen un término único
    Cuando ejecuto una búsqueda con ese término
    Entonces OmniBook devuelve las coincidencias con su capítulo, bloque y fragmento contextual

  Escenario: Protección DRM informada con claridad al usuario
    Dado un archivo MOBI, KFX o DOC cifrado con protección DRM
    Cuando intento abrir el archivo
    Entonces OmniBook rechaza la carga con el error DrmProtected indicando la protección detectada

  Escenario: Incorporación de libros a la estantería principal y extracción de portada
    Dado un libro válido en formato PDF, CBZ, EPUB o TXT
    Cuando lo agrego a la estantería principal y ejecuto la extracción de portada
    Entonces OmniBook conserva la lectura y metadatos en la biblioteca persistente
    Y genera la miniatura de la primera página en caché o un extracto textual inicial si no hay imágenes

  Escenario: Eliminación de un libro de la estantería preservando los demás
    Dado una estantería con varios libros registrados y progreso guardado
    Cuando elimino uno de los libros por su ruta
    Entonces solo ese libro desaparece de la biblioteca
    Y los demás libros mantienen intactos su progreso y marcadores

  Escenario: Paginación determinista y emparejamiento recto/verso de libro virtual
    Dado un libro de texto con múltiples capítulos y un presupuesto fijo de líneas y caracteres por página
    Cuando pagino el libro para el lector virtual
    Entonces todas las palabras se distribuyen en páginas virtuales sin pérdidas
    Y los pliegos emparejan la página inicial a la derecha seguida de pares izquierdo-derecho

  Escenario: Máquina de estados de paso de página por clic o arrastre manual
    Dado un pliego activo en el lector virtual
    Cuando inicio un paso de página por clic o arrastre más allá del umbral
    Entonces la transición avanza hasta completarse y vuelve al estado inactivo
    Y si suelto el arrastre antes del umbral la hoja regresa y se cancela el giro
