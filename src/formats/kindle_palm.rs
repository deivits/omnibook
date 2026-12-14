use std::path::Path;

use crate::container::palmdb::{
    decode_mobi_bytes, decompress_palmdoc, parse_mobi_record0, read_u16_be, strip_trailing_entries,
    MobiHeaderInfo, PalmDb,
};
use crate::encoding::{decode_text_auto, html_to_blocks, plain_text_to_chapters};
use crate::formats::huffcdic::HuffCdicDecoder;
use crate::formats::{chapters_from_blocks, fallback_title};
use crate::model::{Book, BookError, BookFormat, BookMetadata, ViewMode};

pub fn load_mobi_family(path: &Path, data: &[u8], format: BookFormat) -> Result<Book, BookError> {
    let label = format.label();
    let pdb = PalmDb::parse(data, label)?;
    let (info, start_rec) = select_mobi_header(&pdb, format, label)?;
    let end_rec = start_rec
        .saturating_add(info.text_record_count)
        .min(pdb.records.len());
    let text_records = &pdb.records[start_rec..end_rec];

    let raw_bytes = decompress_mobi_records(&pdb.records, text_records, &info, label)?;
    let decoded = decode_mobi_bytes(&raw_bytes, info.encoding_code);
    build_reflow_book(path, format, info.metadata, &decoded, label)
}

pub fn load_pdb(path: &Path, data: &[u8]) -> Result<Book, BookError> {
    let pdb = PalmDb::parse(data, "PDB")?;
    match (&pdb.db_type, &pdb.creator) {
        (b"BOOK", b"MOBI") => load_mobi_family(path, data, BookFormat::Pdb),
        (b"TEXt", b"REAd") => load_palmdoc_pdb(path, &pdb),
        (b"zTXT", b"GPlm") => load_ztxt_pdb(path, &pdb),
        (b"PNRd", b"PPrs") | (b"Data", b"PPrs") => load_ereader_pdb(path, &pdb),
        _ => load_generic_pdb(path, &pdb),
    }
}

fn select_mobi_header(
    pdb: &PalmDb<'_>,
    format: BookFormat,
    label: &'static str,
) -> Result<(MobiHeaderInfo, usize), BookError> {
    let primary = parse_mobi_record0(pdb.records[0], &pdb.name, label)?;
    if format == BookFormat::Azw3 {
        if let Some(boundary) = pdb.records.iter().position(|r| *r == b"BOUNDARY") {
            if let Some(kf8_rec) = pdb.records.get(boundary + 1) {
                if kf8_rec.len() >= 132 && &kf8_rec[16..20] == b"MOBI" {
                    if let Ok(kf8) = parse_mobi_record0(kf8_rec, &pdb.name, label) {
                        if kf8.text_record_count > 0 {
                            return Ok((kf8, boundary + 2));
                        }
                    }
                }
            }
        }
    }
    Ok((primary, 1))
}

fn decompress_mobi_records(
    all_records: &[&[u8]],
    text_records: &[&[u8]],
    info: &MobiHeaderInfo,
    label: &'static str,
) -> Result<Vec<u8>, BookError> {
    let mut out = Vec::new();
    match info.compression {
        1 => {
            for rec in text_records {
                out.extend_from_slice(strip_trailing_entries(rec, info.extra_data_flags));
            }
        }
        2 => {
            for rec in text_records {
                let clean = strip_trailing_entries(rec, info.extra_data_flags);
                out.extend_from_slice(&decompress_palmdoc(clean));
            }
        }
        17480 => {
            let huff_idx = info
                .huff_record_index
                .ok_or_else(|| BookError::ParseFailure {
                    format: label,
                    detail: "faltan tablas HUFF/CDIC para descompresión 17480".to_owned(),
                })?;
            let decoder =
                HuffCdicDecoder::parse(all_records, huff_idx, info.huff_record_count, label)?;
            for rec in text_records {
                let clean = strip_trailing_entries(rec, info.extra_data_flags);
                decoder.decompress(clean, &mut out, label)?;
            }
        }
        other => {
            return Err(BookError::ParseFailure {
                format: label,
                detail: format!("compresión MOBI no soportada ({other})"),
            });
        }
    }
    Ok(out)
}

fn load_palmdoc_pdb(path: &Path, pdb: &PalmDb<'_>) -> Result<Book, BookError> {
    let info = parse_mobi_record0(pdb.records[0], &pdb.name, "PDB")?;
    let end = (1 + info.text_record_count).min(pdb.records.len());
    let mut raw = Vec::new();
    for rec in &pdb.records[1..end] {
        match info.compression {
            1 => raw.extend_from_slice(rec),
            2 => raw.extend_from_slice(&decompress_palmdoc(rec)),
            other => {
                return Err(BookError::ParseFailure {
                    format: "PDB",
                    detail: format!("compresión PalmDOC no soportada ({other})"),
                });
            }
        }
    }
    build_reflow_book(
        path,
        BookFormat::Pdb,
        info.metadata,
        &decode_text_auto(&raw),
        "PDB",
    )
}

fn load_ztxt_pdb(path: &Path, pdb: &PalmDb<'_>) -> Result<Book, BookError> {
    let rec0 = pdb.records[0];
    if rec0.len() < 8 {
        return Err(BookError::CorruptArchive {
            format: "PDB",
            detail: "cabecera zTXT menor a 8 bytes".to_owned(),
        });
    }
    let num_text = (read_u16_be(rec0, 2) as usize).min(pdb.records.len().saturating_sub(1));
    let mut raw = Vec::new();
    for rec in &pdb.records[1..=num_text] {
        if let Some(decoded) = try_zlib(rec) {
            raw.extend_from_slice(&decoded);
        } else {
            raw.extend_from_slice(rec);
        }
    }
    let meta = BookMetadata {
        title: non_empty_or(&pdb.name, || fallback_title(path)),
        ..Default::default()
    };
    build_reflow_book(path, BookFormat::Pdb, meta, &decode_text_auto(&raw), "PDB")
}

fn load_ereader_pdb(path: &Path, pdb: &PalmDb<'_>) -> Result<Book, BookError> {
    let rec0 = pdb.records[0];
    let compression = if rec0.len() >= 2 {
        read_u16_be(rec0, 0)
    } else {
        0
    };
    let count = if rec0.len() >= 26 {
        let c = read_u16_be(rec0, 24) as usize;
        if c > 0 {
            c
        } else {
            pdb.records.len().saturating_sub(1)
        }
    } else {
        pdb.records.len().saturating_sub(1)
    };
    let end = (1 + count).min(pdb.records.len());
    let mut raw = Vec::new();
    for rec in &pdb.records[1..end] {
        if compression == 10 || rec.first() == Some(&0x78) {
            if let Some(buf) = try_zlib(rec) {
                raw.extend_from_slice(&buf);
                continue;
            }
        }
        if compression == 2 {
            raw.extend_from_slice(&decompress_palmdoc(rec));
        } else {
            raw.extend_from_slice(rec);
        }
    }
    let meta = BookMetadata {
        title: non_empty_or(&pdb.name, || fallback_title(path)),
        ..Default::default()
    };
    build_reflow_book(path, BookFormat::Pdb, meta, &decode_text_auto(&raw), "PDB")
}

fn load_generic_pdb(path: &Path, pdb: &PalmDb<'_>) -> Result<Book, BookError> {
    let mut collected = String::new();
    for rec in pdb.records.iter().skip(1) {
        let s = decode_text_auto(rec);
        let printable = s.chars().filter(|c| !c.is_control() || *c == '\n').count();
        if printable > 8 && printable * 4 >= s.chars().count() * 3 {
            collected.push_str(&s);
            collected.push('\n');
        }
    }
    let meta = BookMetadata {
        title: non_empty_or(&pdb.name, || fallback_title(path)),
        ..Default::default()
    };
    build_reflow_book(path, BookFormat::Pdb, meta, &collected, "PDB")
}

fn try_zlib(bytes: &[u8]) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut dec = flate2::read::ZlibDecoder::new(bytes);
    let mut out = Vec::new();
    dec.read_to_end(&mut out).ok()?;
    (!out.is_empty()).then_some(out)
}

fn build_reflow_book(
    path: &Path,
    format: BookFormat,
    mut metadata: BookMetadata,
    text: &str,
    label: &'static str,
) -> Result<Book, BookError> {
    if metadata.title.trim().is_empty() {
        metadata.title = fallback_title(path);
    }
    let chapters = if looks_like_html(text) {
        let (html_title, blocks) = html_to_blocks(text);
        if metadata.title == fallback_title(path) {
            if let Some(t) = html_title {
                metadata.title = t;
            }
        }
        chapters_from_blocks(blocks, &metadata.title)
    } else {
        plain_text_to_chapters(text, &metadata.title)
    };
    if chapters.is_empty() {
        return Err(BookError::EmptyDocument { format: label });
    }
    Ok(Book {
        source_path: path.to_path_buf(),
        format,
        metadata,
        chapters,
        visual_pages: Vec::new(),
        toc: Vec::new(),
        preferred_view: ViewMode::ReflowText,
        warnings: Vec::new(),
    })
}

fn looks_like_html(text: &str) -> bool {
    let sample: String = text
        .chars()
        .take(1024)
        .collect::<String>()
        .to_ascii_lowercase();
    sample.contains("<html")
        || sample.contains("<body")
        || sample.contains("<p>")
        || sample.contains("<p ")
        || sample.contains("<div")
}

fn non_empty_or(s: &str, fallback: impl FnOnce() -> String) -> String {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        fallback()
    } else {
        trimmed.to_owned()
    }
}
