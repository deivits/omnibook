pub mod binary_books;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use flate2::write::DeflateEncoder;
use flate2::Compression;

static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

pub struct TempWorkDir {
    path: PathBuf,
}

impl TempWorkDir {
    pub fn new(prefix: &str) -> Self {
        let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("{prefix}_{}_{seq}", std::process::id()));
        std::fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    pub fn file(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }

    pub fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let p = self.file(name);
        std::fs::write(&p, bytes).expect("write fixture file");
        p
    }
}

impl Drop for TempWorkDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

pub fn build_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (idx, (name, data)) in entries.iter().enumerate() {
        let local_offset = out.len() as u32;
        let name_bytes = name.as_bytes();
        let (method, compressed) = if idx % 2 == 0 {
            let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
            enc.write_all(data).expect("deflate write");
            (8u16, enc.finish().expect("deflate finish"))
        } else {
            (0u16, (*data).to_vec())
        };
        let crc = crc32(data);

        out.extend_from_slice(&0x0403_4B50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(&compressed);

        central.extend_from_slice(&0x0201_4B50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&method.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&local_offset.to_le_bytes());
        central.extend_from_slice(name_bytes);
    }
    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4B50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

pub fn tiny_ppm(width: u32, height: u32, r: u8, g: u8, b: u8) -> Vec<u8> {
    let mut out = format!("P6\n{width} {height}\n255\n").into_bytes();
    for _ in 0..(width * height) {
        out.extend_from_slice(&[r, g, b]);
    }
    out
}

pub fn tiny_png(width: u32, height: u32) -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(width, height, image::Rgba([40, 120, 200, 255]));
    let mut buf = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut buf, image::ImageFormat::Png)
        .expect("encode png");
    buf.into_inner()
}

pub fn make_epub(sentinel_a: &str, sentinel_b: &str) -> Vec<u8> {
    let container = br#"<?xml version="1.0"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles>
</container>"#;
    let opf = br#"<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:title>Atlas EPUB</dc:title>
    <dc:creator>Autora Prueba</dc:creator>
    <dc:language>es</dc:language>
  </metadata>
  <manifest>
    <item id="c1" href="text/ch%201.xhtml" media-type="application/xhtml+xml"/>
    <item id="c2" href="text/ch2.xhtml" media-type="application/xhtml+xml"/>
  </manifest>
  <spine><itemref idref="c1"/><itemref idref="c2"/></spine>
</package>"#;
    let ch1 = format!(
        "<html><head><title>Primero</title></head><body><h1>Capítulo Uno</h1><p>{sentinel_a}</p></body></html>"
    );
    let ch2 = format!(
        "<html><head><title>Segundo</title></head><body><h1>Capítulo Dos</h1><p>{sentinel_b}</p></body></html>"
    );
    build_zip(&[
        ("mimetype", b"application/epub+zip"),
        ("META-INF/container.xml", container),
        ("OEBPS/content.opf", opf),
        ("OEBPS/text/ch 1.xhtml", ch1.as_bytes()),
        ("OEBPS/text/ch2.xhtml", ch2.as_bytes()),
    ])
}

pub fn make_fb2(sentinel: &str) -> Vec<u8> {
    let img_b64 = STANDARD.encode(tiny_png(4, 4));
    format!(
        r##"<?xml version="1.0" encoding="utf-8"?>
<FictionBook xmlns="http://www.gribuser.ru/xml/fictionbook/2.0" xmlns:l="http://www.w3.org/1999/xlink">
  <description>
    <title-info>
      <book-title>Crónica FB2</book-title>
      <author><first-name>Ada</first-name><last-name>Lovelace</last-name></author>
      <lang>es</lang>
      <coverpage><image l:href="#cover.png"/></coverpage>
      <annotation><p>Resumen de prueba</p></annotation>
    </title-info>
  </description>
  <body>
    <section>
      <title><p>Prólogo</p></title>
      <p>{sentinel}</p>
      <image l:href="#cover.png"/>
    </section>
  </body>
  <binary id="cover.png" content-type="image/png">{img_b64}</binary>
</FictionBook>"##
    )
    .into_bytes()
}

pub fn make_docx(sentinel: &str) -> Vec<u8> {
    let core = br#"<?xml version="1.0"?>
<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/">
  <dc:title>Memoria DOCX</dc:title>
  <dc:creator>Equipo OmniBook</dc:creator>
</cp:coreProperties>"#;
    let doc = format!(
        r#"<?xml version="1.0"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:body>
    <w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Sección Inicial</w:t></w:r></w:p>
    <w:p><w:r><w:t>{sentinel}</w:t></w:r></w:p>
  </w:body>
</w:document>"#
    );
    build_zip(&[
        ("docProps/core.xml", core),
        ("word/document.xml", doc.as_bytes()),
    ])
}

pub fn make_odt(sentinel: &str) -> Vec<u8> {
    let meta = br#"<?xml version="1.0"?>
<office:document-meta xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:dc="http://purl.org/dc/elements/1.1/">
  <office:meta><dc:title>Informe ODT</dc:title><dc:creator>Autora ODT</dc:creator></office:meta>
</office:document-meta>"#;
    let content = format!(
        r#"<?xml version="1.0"?>
<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0">
  <office:body><office:text>
    <text:h text:outline-level="1">Introducción</text:h>
    <text:p>{sentinel}</text:p>
  </office:text></office:body>
</office:document-content>"#
    );
    build_zip(&[
        ("mimetype", b"application/vnd.oasis.opendocument.text"),
        ("meta.xml", meta),
        ("content.xml", content.as_bytes()),
    ])
}

pub fn make_xps(sentinel: &str) -> Vec<u8> {
    let fdseq = br#"<FixedDocumentSequence><DocumentReference Source="/Documents/1/FixedDocument.fdoc"/></FixedDocumentSequence>"#;
    let fdoc = br#"<FixedDocument><PageContent Source="Pages/1.fpage"/></FixedDocument>"#;
    let page1 = format!(
        r#"<FixedPage Width="816" Height="1056"><Glyphs UnicodeString="{sentinel}"/></FixedPage>"#
    );
    build_zip(&[
        ("FixedDocumentSequence.fdseq", fdseq),
        ("Documents/1/FixedDocument.fdoc", fdoc),
        ("Documents/1/Pages/1.fpage", page1.as_bytes()),
    ])
}

pub fn make_cbz() -> Vec<u8> {
    let p1 = tiny_png(6, 4);
    let p2 = tiny_png(8, 5);
    build_zip(&[("page_10.png", &p2), ("page_2.png", &p1)])
}

pub fn make_cbr_archive(work: &TempWorkDir, name: &str) -> PathBuf {
    let p1 = work.write("cbr_src_1.png", &tiny_png(7, 5));
    let p2 = work.write("cbr_src_2.png", &tiny_png(9, 6));
    let dest = work.file(name);
    if Command::new("7z")
        .arg("a")
        .arg("-t7z")
        .arg(&dest)
        .arg(&p1)
        .arg(&p2)
        .output()
        .is_ok_and(|o| o.status.success())
    {
        let _ = std::fs::remove_file(&p1);
        let _ = std::fs::remove_file(&p2);
        return dest;
    }
    let _ = std::fs::remove_file(&p1);
    let _ = std::fs::remove_file(&p2);
    work.write(name, &make_cbz())
}

pub fn make_djvu(work: &TempWorkDir, name: &str, sentinel: &str) -> PathBuf {
    let ppm_path = work.write("djvu_src.ppm", &tiny_ppm(16, 16, 220, 180, 90));
    let out_path = work.file(name);
    if Command::new("c44")
        .arg(&ppm_path)
        .arg(&out_path)
        .output()
        .is_ok_and(|o| o.status.success())
    {
        let _ = std::fs::remove_file(&ppm_path);
        return out_path;
    }
    let _ = std::fs::remove_file(&ppm_path);
    work.write(name, &make_minimal_djvu_bytes(sentinel))
}

pub fn make_minimal_djvu_bytes(sentinel: &str) -> Vec<u8> {
    let info = [0u8, 16, 0, 16, 24, 0, 100, 0, 22, 0];
    let text_bytes = sentinel.as_bytes();
    let mut txta = Vec::with_capacity(3 + text_bytes.len());
    txta.push(((text_bytes.len() >> 16) & 0xFF) as u8);
    txta.push(((text_bytes.len() >> 8) & 0xFF) as u8);
    txta.push((text_bytes.len() & 0xFF) as u8);
    txta.extend_from_slice(text_bytes);

    let mut body = Vec::new();
    body.extend_from_slice(b"DJVU");
    push_iff_chunk(&mut body, b"INFO", &info);
    push_iff_chunk(&mut body, b"TXTa", &txta);

    let mut out = Vec::new();
    out.extend_from_slice(b"AT&TFORM");
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend_from_slice(&body);
    out
}

fn push_iff_chunk(dst: &mut Vec<u8>, id: &[u8; 4], payload: &[u8]) {
    dst.extend_from_slice(id);
    dst.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    dst.extend_from_slice(payload);
    if payload.len() % 2 == 1 {
        dst.push(0);
    }
}

pub fn assert_temp_file_readable(p: &Path) {
    assert!(p.exists(), "fixture missing at {}", p.display());
}
