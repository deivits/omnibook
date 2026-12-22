# OmniBook

Lector universal de libros digitales y documentos escrito en Rust con interfaz gráfica en `egui`/`eframe` y soporte para Linux de escritorio y Android. Abre 20 formatos: EPUB, PDF, AZW, AZW3, KFX, MOBI, FB2, DjVu, HTML, HTM, TXT, RTF, DOC, DOCX, ODT, CBR, CBZ, XPS, LIT y PDB.

## Capturas de pantalla

### Escritorio

#### Biblioteca con estantería 3D

![Biblioteca de OmniBook en escritorio con estantería 3D y tema Bosque](docs/screenshots/desktop-biblioteca.png)

#### Modo libro virtual

![Lector de libro virtual a doble página en escritorio](docs/screenshots/desktop-libro-3d.png)

#### Panel de estudio, notas y marcadores

![Panel de estudio con notas filtrables, marcadores y exportación a Markdown](docs/screenshots/desktop-estudio.png)

#### Configuración y 20 formatos compatibles

![Pantalla de configuración con temas de lectura y los 20 formatos soportados](docs/screenshots/desktop-configuracion.png)

### Móvil (Android)

<table>
  <tr>
    <th align="center">Biblioteca</th>
    <th align="center">Libro virtual</th>
    <th align="center">Panel de estudio</th>
  </tr>
  <tr>
    <td align="center"><img src="docs/screenshots/mobile-biblioteca.png" alt="Biblioteca de OmniBook en móvil con tema Papel" width="260" /></td>
    <td align="center"><img src="docs/screenshots/mobile-libro-3d.png" alt="Lector de libro virtual en móvil" width="260" /></td>
    <td align="center"><img src="docs/screenshots/mobile-estudio.png" alt="Panel de estudio, notas y marcadores en móvil" width="260" /></td>
  </tr>
</table>

## Capacidades principales

- Tres modos de lectura: texto continuo, páginas visuales y libro virtual a doble página.
- Cuatro temas de lectura: Obsidiana, Bosque, Sepia y Papel.
- Panel de estudio con notas categorizadas, marcadores y exportación a Markdown.
- Importación individual o recursiva de carpetas y colecciones locales.
- Interfaz adaptativa para escritorio y pantallas móviles Android.

## Compilación y uso

```bash
cargo build --release
./target/release/omnibook [ARCHIVO]
```

Comandos disponibles por terminal:

```bash
omnibook --formats               # Lista los 20 formatos soportados y herramientas del sistema
omnibook --inspect <ARCHIVO>     # Muestra metadatos, capítulos y páginas del libro
omnibook --dump-text <ARCHIVO>   # Extrae el texto plano del libro a stdout
omnibook --export-notes <ARCHIVO> # Exporta notas y marcadores en Markdown
omnibook --help
```

Para compilar el paquete Android:

```bash
./android/build_apk.sh
```
