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

  Escenario: Apertura rápida sin bloqueo y carga perezosa de páginas visuales
    Dado un archivo PDF o un cómic CBZ/CBR con múltiples páginas
    Cuando lo abro desde la interfaz interactiva
    Entonces el libro responde sin decodificar todas las páginas en memoria RAM
    Y las páginas visibles y vecinas se renderizan en segundo plano con prioridad para la vista actual
    Y si cambio de libro o de nivel de zoom las tareas obsoletas se cancelan automáticamente

  Escenario: Índice jerárquico de PDF y búsqueda insensible a acentos conectada a páginas visuales
    Dado un documento PDF con marcadores de índice y texto con acentos distribuido en varias páginas
    Cuando abro el PDF y busco un término sin tilde
    Entonces OmniBook extrae el índice jerárquico con sus niveles y páginas destino
    Y la búsqueda encuentra coincidencias ignorando tildes y mayúsculas indicando la página exacta y un fragmento centrado

  Escenario: Notas de estudio, resaltados y exportación a Markdown para Obsidian
    Dado un libro abierto en OmniBook
    Cuando guardo una nota con color y cita en una página o párrafo y exporto el cuaderno de estudio
    Entonces la nota persiste con compatibilidad retroactiva en la biblioteca
    Y la exportación genera un archivo Markdown con frontmatter YAML, citas, etiquetas y marcadores ordenados por ubicación

  Escenario: Importación recursiva de carpetas de libros a la biblioteca sin perder libros previos
    Dado una carpeta con subcarpetas que contiene libros en distintos formatos compatibles junto a archivos no soportados y directorios ocultos
    Cuando importo esa carpeta en OmniBook desde el botón de carpeta o arrastrándola a la ventana
    Entonces OmniBook reconoce recursivamente cada libro compatible sin incluir archivos ajenos ni carpetas ocultas
    Y los agrega a la biblioteca conservando más de 25 libros y el progreso de los ya existentes

  Escenario: Estantería 3D minimalista con rotación al pasar el cursor, tapas geométricas y colecciones automáticas
    Dado una biblioteca con libros en distintas carpetas con y sin portada visual y distinto porcentaje de lectura
    Cuando navego la estantería 3D y paso el cursor por encima de un libro
    Entonces el libro rota suavemente de perfil a vista frontal elevándose sobre la repisa
    Y los libros sin portada muestran una tapa minimalista con título, autor y motivo geométrico determinista
    Y las colecciones, marcadores globales, notas y estadísticas reflejan fielmente el estado de la biblioteca
