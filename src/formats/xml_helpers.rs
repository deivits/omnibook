use quick_xml::events::{BytesStart, BytesText, Event};
use quick_xml::Reader;

use crate::encoding::collapse_ws;
use crate::model::BookMetadata;

pub fn local_tag(raw: &[u8]) -> String {
    let s = std::str::from_utf8(raw).unwrap_or("");
    s.rsplit(':').next().unwrap_or(s).to_ascii_lowercase()
}

pub fn attr_value(e: &BytesStart<'_>, reader: &Reader<&[u8]>, names: &[&str]) -> Option<String> {
    for attr in e.attributes().flatten() {
        let full = std::str::from_utf8(attr.key.as_ref()).unwrap_or("");
        let local = full.rsplit(':').next().unwrap_or(full);
        if names
            .iter()
            .any(|n| n.eq_ignore_ascii_case(full) || n.eq_ignore_ascii_case(local))
        {
            if let Ok(val) = attr
                .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
            {
                return Some(val.into_owned());
            }
        }
    }
    None
}

pub fn text_unescaped(e: &BytesText<'_>) -> Option<String> {
    let raw = e.decode().ok()?;
    Some(
        quick_xml::escape::unescape(&raw)
            .map(|c| c.into_owned())
            .unwrap_or_else(|_| raw.into_owned()),
    )
}

pub fn parse_dublin_core(xml: &str) -> BookMetadata {
    let mut reader = Reader::from_str(xml);
    let mut meta = BookMetadata::default();
    let mut active: Option<String> = None;
    let mut buf = String::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let tag = local_tag(e.name().as_ref());
                if matches!(
                    tag.as_str(),
                    "title" | "creator" | "language" | "publisher" | "description"
                ) {
                    active = Some(tag);
                    buf.clear();
                }
            }
            Ok(Event::Text(e)) if active.is_some() => {
                if let Some(txt) = text_unescaped(&e) {
                    buf.push_str(&txt);
                }
            }
            Ok(Event::End(e)) => {
                let tag = local_tag(e.name().as_ref());
                if active.as_deref() == Some(tag.as_str()) {
                    assign_meta_field(&mut meta, &tag, &collapse_ws(&buf));
                    active = None;
                    buf.clear();
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    meta
}

pub fn assign_meta_field(meta: &mut BookMetadata, tag: &str, val: &str) {
    if val.is_empty() {
        return;
    }
    match tag {
        "title" if meta.title.is_empty() => meta.title = val.to_owned(),
        "creator" if meta.author.is_none() => meta.author = Some(val.to_owned()),
        "language" if meta.language.is_none() => meta.language = Some(val.to_owned()),
        "publisher" if meta.publisher.is_none() => meta.publisher = Some(val.to_owned()),
        "description" if meta.description.is_none() => meta.description = Some(val.to_owned()),
        _ => {}
    }
}

pub fn resolve_zip_path(base_dir: &str, rel: &str) -> String {
    if rel.starts_with('/') || base_dir.is_empty() {
        return rel.trim_start_matches('/').to_owned();
    }
    let mut parts: Vec<&str> = base_dir.split('/').filter(|s| !s.is_empty()).collect();
    for seg in rel.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

pub fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
