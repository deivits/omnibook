# language: es
Característica: Identidad visual de OmniBook

  Escenario: Reconocer el menú en todos los temas
    Dado que abro la biblioteca con cualquiera de los temas
    Cuando veo el panel lateral
    Entonces junto a OmniBook aparece un libro abierto con una estrella encima
    Y cada sección tiene un icono con un detalle sólido en el color de la sección
      | Biblioteca    |
      | Colecciones   |
      | Marcadores    |
      | Notas         |
      | Estadísticas  |
      | Configuración |
    Y la lupa del buscador tiene un mango sólido
