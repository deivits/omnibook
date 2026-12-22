# language: es
Característica: Uso nativo de OmniBook en Android
  Escenario: Navegación adaptada a pantalla móvil vertical con insets del sistema
    Dado que abro OmniBook en una pantalla compacta de 390 por 844 puntos
    Cuando visualizo la biblioteca
    Entonces veo la barra de navegación inferior móvil respetando los insets del sistema
    Y no se muestra el panel lateral fijo de escritorio

  Escenario: Lectura PDF ajustada al ancho con pinch-to-zoom
    Dado que abro un libro PDF en pantalla móvil compacta
    Entonces el lector elige vista de Páginas ajustada al ancho sin recortar texto
    Y al pellizcar con dos dedos el zoom escala dentro de los límites permitidos

  Escenario: Barra superior táctil sin glifos rotos en móvil
    Dado que leo un libro en pantalla móvil compacta
    Entonces la barra superior usa controles amplios sin el carácter faltante

  Escenario: Puente nativo Android para selector de archivos, barras y renderizado PDF
    Dado que el puente local de Android está activo con un token de sesión
    Cuando OmniBook solicita importar libros, consultar intents entrantes o renderizar una página PDF
    Entonces el puente autentica la petición y devuelve rutas o la imagen decodificada
    Y rechaza peticiones con un token inválido
