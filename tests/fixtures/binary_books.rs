use std::io::Write;

use flate2::write::ZlibEncoder;
use flate2::Compression;

pub fn make_pdf(sentinel: &str) -> Vec<u8> {
    let stream_body = format!("BT /F1 12 Tf 20 100 Td ({sentinel}) Tj ET");
    let obj1 = "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_owned();
    let obj2 = "2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n".to_owned();
    let obj3 = "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>\nendobj\n".to_owned();
    let obj4 = format!(
        "4 0 obj\n<< /Length {} >>\nstream\n{stream_body}\nendstream\nendobj\n",
        stream_body.len()
    );
    let obj5 =
        "5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n".to_owned();

    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for obj in [&obj1, &obj2, &obj3, &obj4, &obj5] {
        offsets.push(out.len());
        out.extend_from_slice(obj.as_bytes());
    }
    let xref_pos = out.len();
    out.extend_from_slice(b"xref\n0 6\n0000000000 65535 f \n");
    for off in offsets {
        out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref_pos}\n%%EOF\n").as_bytes(),
    );
    out
}

pub fn make_rtf(title: &str, author: &str, sentinel: &str) -> Vec<u8> {
    format!(
        "{{\\rtf1\\ansi\\deff0{{\\fonttbl{{\\f0 Arial;}}}}{{\\info{{\\title {title}}}{{\\author {author}}}}}{{\\*\\ignore hidden}}Hola mundo.\\par {sentinel}\\par}}"
    )
    .into_bytes()
}

pub fn make_doc(sentinel: &str, encrypted: bool) -> Vec<u8> {
    make_doc_with_encoding(sentinel, encrypted, false)
}

pub fn make_doc_with_encoding(sentinel: &str, encrypted: bool, cp1252: bool) -> Vec<u8> {
    let (text_bytes, char_count, fc_val) = if cp1252 {
        (
            sentinel.as_bytes().to_vec(),
            sentinel.len() as u32,
            (0x0200u32 * 2) | 0x4000_0000,
        )
    } else {
        let utf16: Vec<u8> = sentinel.encode_utf16().flat_map(u16::to_le_bytes).collect();
        (utf16, sentinel.encode_utf16().count() as u32, 0x0200u32)
    };

    let mut clx = Vec::new();
    clx.push(0x02);
    clx.extend_from_slice(&16u32.to_le_bytes());
    clx.extend_from_slice(&0u32.to_le_bytes());
    clx.extend_from_slice(&char_count.to_le_bytes());
    clx.extend_from_slice(&0u16.to_le_bytes());
    clx.extend_from_slice(&fc_val.to_le_bytes());
    clx.extend_from_slice(&0u16.to_le_bytes());

    let mut word_doc = vec![0u8; 0x0200 + text_bytes.len()];
    word_doc[0..2].copy_from_slice(&0xA5ECu16.to_le_bytes());
    let flags: u16 = if encrypted { 0x0300 } else { 0x0200 };
    word_doc[10..12].copy_from_slice(&flags.to_le_bytes());
    word_doc[0x01A2..0x01A6].copy_from_slice(&0u32.to_le_bytes());
    word_doc[0x01A6..0x01AA].copy_from_slice(&(clx.len() as u32).to_le_bytes());
    word_doc[0x0200..].copy_from_slice(&text_bytes);

    build_cfbf(&[("WordDocument", &word_doc), ("1Table", &clx)])
}

fn build_cfbf(streams: &[(&str, &[u8])]) -> Vec<u8> {
    let sec = 512usize;
    let mut dir = vec![0u8; sec];
    write_cfbf_dir_entry(&mut dir[0..128], "Root Entry", 5, 0xFFFF_FFFE, 0);

    let mut fat = [0xFFFF_FFFFu32; 128];
    fat[0] = 0xFFFF_FFFD; // FAT sector
    fat[1] = 0xFFFF_FFFE; // Directory sector

    let mut next_sec = 2u32;
    let mut data_sectors = Vec::new();

    for (idx, (name, bytes)) in streams.iter().enumerate() {
        let start_sec = next_sec;
        let needed = bytes.len().div_ceil(sec).max(1);
        for k in 0..needed {
            let cur = start_sec + k as u32;
            fat[cur as usize] = if k + 1 < needed { cur + 1 } else { 0xFFFF_FFFE };
            let mut block = vec![0u8; sec];
            let off = k * sec;
            if off < bytes.len() {
                let take = (bytes.len() - off).min(sec);
                block[..take].copy_from_slice(&bytes[off..off + take]);
            }
            data_sectors.extend_from_slice(&block);
        }
        next_sec += needed as u32;
        let slot = (idx + 1) * 128;
        write_cfbf_dir_entry(
            &mut dir[slot..slot + 128],
            name,
            2,
            start_sec,
            bytes.len() as u32,
        );
    }

    let mut hdr = vec![0u8; sec];
    hdr[0..8].copy_from_slice(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]);
    hdr[24..26].copy_from_slice(&0x003Eu16.to_le_bytes());
    hdr[26..28].copy_from_slice(&0x0003u16.to_le_bytes());
    hdr[28..30].copy_from_slice(&0xFFFEu16.to_le_bytes());
    hdr[30..32].copy_from_slice(&9u16.to_le_bytes());
    hdr[32..34].copy_from_slice(&6u16.to_le_bytes());
    hdr[44..48].copy_from_slice(&1u32.to_le_bytes());
    hdr[48..52].copy_from_slice(&1u32.to_le_bytes());
    hdr[56..60].copy_from_slice(&0u32.to_le_bytes());
    hdr[60..64].copy_from_slice(&0xFFFF_FFFEu32.to_le_bytes());
    hdr[68..72].copy_from_slice(&0xFFFF_FFFEu32.to_le_bytes());
    hdr[76..80].copy_from_slice(&0u32.to_le_bytes());
    for i in 1..109 {
        hdr[76 + i * 4..80 + i * 4].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
    }

    let mut out = Vec::new();
    out.extend_from_slice(&hdr);
    for entry in fat {
        out.extend_from_slice(&entry.to_le_bytes());
    }
    out.extend_from_slice(&dir);
    out.extend_from_slice(&data_sectors);
    out
}

fn write_cfbf_dir_entry(slot: &mut [u8], name: &str, obj_type: u8, start: u32, size: u32) {
    let mut utf16: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
    utf16.extend_from_slice(&[0, 0]);
    slot[..utf16.len()].copy_from_slice(&utf16);
    slot[64..66].copy_from_slice(&(utf16.len() as u16).to_le_bytes());
    slot[66] = obj_type;
    slot[116..120].copy_from_slice(&start.to_le_bytes());
    slot[120..124].copy_from_slice(&size.to_le_bytes());
}

pub fn make_palmdb(name: &str, db_type: &[u8; 4], creator: &[u8; 4], records: &[&[u8]]) -> Vec<u8> {
    let mut out = vec![0u8; 78 + records.len() * 8];
    let nb = name.as_bytes();
    let nlen = nb.len().min(31);
    out[..nlen].copy_from_slice(&nb[..nlen]);
    out[60..64].copy_from_slice(db_type);
    out[64..68].copy_from_slice(creator);
    out[76..78].copy_from_slice(&(records.len() as u16).to_be_bytes());

    let mut offset = out.len();
    for (idx, rec) in records.iter().enumerate() {
        let slot = 78 + idx * 8;
        out[slot..slot + 4].copy_from_slice(&(offset as u32).to_be_bytes());
        out.extend_from_slice(rec);
        offset += rec.len();
    }
    out
}

pub fn make_mobi_record0(
    compression: u16,
    text_recs: u16,
    encryption: u16,
    title: &str,
    author: &str,
    huff: Option<(u32, u32)>,
) -> Vec<u8> {
    let mut exth = Vec::new();
    exth.extend_from_slice(b"EXTH");
    exth.extend_from_slice(&0u32.to_be_bytes());
    exth.extend_from_slice(&2u32.to_be_bytes());
    push_exth_str(&mut exth, 100, author);
    push_exth_str(&mut exth, 503, title);
    let exth_len = exth.len() as u32;
    exth[4..8].copy_from_slice(&exth_len.to_be_bytes());

    let mobi_hdr_len = 232usize;
    let full_name_off = 16 + mobi_hdr_len + exth.len();
    let mut rec0 = vec![0u8; full_name_off + title.len()];
    rec0[0..2].copy_from_slice(&compression.to_be_bytes());
    rec0[8..10].copy_from_slice(&text_recs.to_be_bytes());
    rec0[12..14].copy_from_slice(&encryption.to_be_bytes());

    rec0[16..20].copy_from_slice(b"MOBI");
    rec0[20..24].copy_from_slice(&(mobi_hdr_len as u32).to_be_bytes());
    rec0[28..32].copy_from_slice(&65001u32.to_be_bytes());
    rec0[84..88].copy_from_slice(&(full_name_off as u32).to_be_bytes());
    rec0[88..92].copy_from_slice(&(title.len() as u32).to_be_bytes());
    if let Some((idx, cnt)) = huff {
        rec0[112..116].copy_from_slice(&idx.to_be_bytes());
        rec0[116..120].copy_from_slice(&cnt.to_be_bytes());
    } else {
        rec0[112..116].copy_from_slice(&u32::MAX.to_be_bytes());
    }
    rec0[128..132].copy_from_slice(&0x40u32.to_be_bytes());
    rec0[16 + mobi_hdr_len..full_name_off].copy_from_slice(&exth);
    rec0[full_name_off..].copy_from_slice(title.as_bytes());
    rec0
}

fn push_exth_str(dst: &mut Vec<u8>, kind: u32, val: &str) {
    let b = val.as_bytes();
    dst.extend_from_slice(&kind.to_be_bytes());
    dst.extend_from_slice(&((8 + b.len()) as u32).to_be_bytes());
    dst.extend_from_slice(b);
}

pub fn make_mobi(title: &str, author: &str, html: &str, encryption: u16) -> Vec<u8> {
    let rec0 = make_mobi_record0(1, 1, encryption, title, author, None);
    make_palmdb(title, b"BOOK", b"MOBI", &[&rec0, html.as_bytes()])
}

pub fn make_azw3(title: &str, author: &str, html: &str) -> Vec<u8> {
    let rec0 = make_mobi_record0(1, 0, 0, title, author, None);
    let kf8 = make_mobi_record0(1, 1, 0, title, author, None);
    make_palmdb(
        title,
        b"BOOK",
        b"MOBI",
        &[&rec0, b"BOUNDARY", &kf8, html.as_bytes()],
    )
}

pub fn make_huffcdic_mobi(title: &str, text: &str) -> Vec<u8> {
    let rec0 = make_mobi_record0(17480, 1, 0, title, "Huff Author", Some((2, 2)));
    let mut huff = vec![0u8; 24 + 256 * 4 + 64 * 4];
    huff[0..8].copy_from_slice(b"HUFF\x00\x00\x00\x18");
    huff[8..12].copy_from_slice(&24u32.to_be_bytes());
    huff[12..16].copy_from_slice(&(24u32 + 1024).to_be_bytes());
    for b in 0..256u32 {
        let entry = (255u32 << 8) | 0x80 | 8;
        let off = 24 + (b as usize) * 4;
        huff[off..off + 4].copy_from_slice(&entry.to_be_bytes());
    }
    let mut cdic = vec![0u8; 16 + 256 * 2 + 256 * 3];
    cdic[0..8].copy_from_slice(b"CDIC\x00\x00\x00\x10");
    cdic[8..12].copy_from_slice(&256u32.to_be_bytes());
    cdic[12..16].copy_from_slice(&8u32.to_be_bytes());
    for slice in 0..256usize {
        let rel_off = 512 + slice * 3;
        cdic[16 + slice * 2..18 + slice * 2].copy_from_slice(&(rel_off as u16).to_be_bytes());
        let p = 16 + rel_off;
        cdic[p..p + 2].copy_from_slice(&(0x8001u16).to_be_bytes());
        cdic[p + 2] = (255 - slice) as u8;
    }
    make_palmdb(
        title,
        b"BOOK",
        b"MOBI",
        &[&rec0, text.as_bytes(), &huff, &cdic],
    )
}

pub fn make_pdb_ztxt(title: &str, text: &str) -> Vec<u8> {
    let mut rec0 = vec![0u8; 16];
    rec0[2..4].copy_from_slice(&1u16.to_be_bytes());
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
    enc.write_all(text.as_bytes()).expect("zlib write");
    let compressed = enc.finish().expect("zlib finish");
    make_palmdb(title, b"zTXT", b"GPlm", &[&rec0, &compressed])
}

pub fn make_kfx_ion(title: &str, author: &str, body: &str) -> Vec<u8> {
    let mut out = vec![0xE0, 0x01, 0x00, 0xEA];
    let sym_list = [
        ion_string("title"),
        ion_string("author"),
        ion_string("content"),
    ]
    .concat();
    let sym_list_val = ion_value(0xB, &sym_list);
    let mut sym_struct = Vec::new();
    push_var_uint(&mut sym_struct, 7); // SID 7 = symbols
    sym_struct.extend_from_slice(&sym_list_val);
    let sym_struct_val = ion_value(0xD, &sym_struct);
    let mut annot_body = Vec::new();
    push_var_uint(&mut annot_body, 1); // annot len = 1 byte
    push_var_uint(&mut annot_body, 3); // SID 3 = $ion_symbol_table
    annot_body.extend_from_slice(&sym_struct_val);
    out.extend_from_slice(&ion_value(0xE, &annot_body));

    let mut book_struct = Vec::new();
    push_var_uint(&mut book_struct, 10); // "title"
    book_struct.extend_from_slice(&ion_string(title));
    push_var_uint(&mut book_struct, 11); // "author"
    book_struct.extend_from_slice(&ion_string(author));
    push_var_uint(&mut book_struct, 12); // "content"
    book_struct.extend_from_slice(&ion_string(body));
    out.extend_from_slice(&ion_value(0xD, &book_struct));
    out
}

fn ion_string(s: &str) -> Vec<u8> {
    ion_value(0x8, s.as_bytes())
}

fn ion_value(tid: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    if payload.len() < 14 {
        out.push((tid << 4) | (payload.len() as u8));
    } else {
        out.push((tid << 4) | 0x0E);
        push_var_uint(&mut out, payload.len());
    }
    out.extend_from_slice(payload);
    out
}

fn push_var_uint(dst: &mut Vec<u8>, mut v: usize) {
    let mut bytes = Vec::new();
    loop {
        bytes.push((v & 0x7F) as u8);
        v >>= 7;
        if v == 0 {
            break;
        }
    }
    bytes.reverse();
    if let Some(last) = bytes.last_mut() {
        *last |= 0x80;
    }
    dst.extend_from_slice(&bytes);
}

pub fn make_lit(title: &str, sentinel: &str) -> Vec<u8> {
    let mut out = b"ITOLITLS\x01\x00\x00\x00\x28\x00\x00\x00".to_vec();
    out.resize(40, 0);
    let html = format!(
        "<html><head><title>{title}</title></head><body><h1>Inicio</h1><p>{sentinel}</p></body></html>"
    );
    out.extend_from_slice(html.as_bytes());
    out
}
