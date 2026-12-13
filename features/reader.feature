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
