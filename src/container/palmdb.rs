use crate::encoding::{decode_cp1252, decode_text_auto};
use crate::model::{BookError, BookMetadata};

pub struct PalmDb<'a> {
    pub name: String,
    pub db_type: [u8; 4],
    pub creator: [u8; 4],
    pub records: Vec<&'a [u8]>,
}

impl<'a> PalmDb<'a> {
    pub fn parse(data: &'a [u8], format_label: &'static str) -> Result<Self, BookError> {
        if data.len() < 78 {
            return Err(BookError::CorruptArchive {
                format: format_label,
                detail: "cabecera PalmDB menor a 78 bytes".to_owned(),
            });
        }
        let raw_name = &data[0..32];
        let name_end = raw_name.iter().position(|&b| b == 0).unwrap_or(32);
        let name = decode_cp1252(&raw_name[..name_end]).trim().to_owned();

        let mut db_type = [0u8; 4];
        db_type.copy_from_slice(&data[60..64]);
        let mut creator = [0u8; 4];
        creator.copy_from_slice(&data[64..68]);

        let num_records = read_u16_be(data, 76) as usize;
        let table_end = 78 + num_records.saturating_mul(8);
        if num_records == 0 || table_end > data.len() {
            return Err(BookError::CorruptArchive {
                format: format_label,
                detail: "tabla de registros PalmDB inválida o vacía".to_owned(),
            });
        }

        let mut offsets = Vec::with_capacity(num_records);
        for i in 0..num_records {
            let off = read_u32_be(data, 78 + i * 8) as usize;
            if off > data.len() {
                return Err(BookError::CorruptArchive {
                    format: format_label,
                    detail: format!("offset de registro PalmDB #{i} fuera de rango"),
                });
            }
            offsets.push(off);
        }

        let mut records = Vec::with_capacity(num_records);
        for i in 0..num_records {
            let start = offsets[i];
            let end = if i + 1 < num_records {
                offsets[i + 1].max(start)
            } else {
                data.len()
            };
            if end > data.len() {
                return Err(BookError::CorruptArchive {
                    format: format_label,
                    detail: format!("registro PalmDB #{i} truncado"),
                });
            }
            records.push(&data[start..end]);
        }

        Ok(Self {
            name,
            db_type,
            creator,
            records,
        })
    }
}

pub fn decompress_palmdoc(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len() * 2);
    let mut i = 0;
    while i < input.len() {
        let byte = input[i];
        i += 1;
        match byte {
            0x00 => out.push(0x00),
            0x01..=0x08 => {
                let count = byte as usize;
                let end = (i + count).min(input.len());
                out.extend_from_slice(&input[i..end]);
                i = end;
            }
            0x09..=0x7F => out.push(byte),
            0x80..=0xBF => {
                if i >= input.len() {
                    break;
                }
                let next = input[i];
                i += 1;
                let pair = ((byte as u16) << 8) | (next as u16);
                let distance = ((pair >> 3) & 0x07FF) as usize;
                let length = ((pair & 0x07) + 3) as usize;
                if distance == 0 || distance > out.len() {
                    continue;
                }
                for _ in 0..length {
                    let src = out.len() - distance;
                    let val = out[src];
                    out.push(val);
                }
            }
            0xC0..=0xFF => {
                out.push(b' ');
                out.push(byte ^ 0x80);
            }
        }
    }
    out
}

pub struct MobiHeaderInfo {
    pub compression: u16,
    pub text_record_count: usize,
    pub encoding_code: u32,
    pub metadata: BookMetadata,
    pub huff_record_index: Option<usize>,
    pub huff_record_count: usize,
    pub extra_data_flags: u32,
}

pub fn parse_mobi_record0(
    rec0: &[u8],
    fallback_name: &str,
    format_label: &'static str,
) -> Result<MobiHeaderInfo, BookError> {
    if rec0.len() < 16 {
        return Err(BookError::CorruptArchive {
            format: format_label,
            detail: "registro 0 PalmDOC/MOBI demasiado corto".to_owned(),
        });
    }
    let compression = read_u16_be(rec0, 0);
    let text_record_count = read_u16_be(rec0, 8) as usize;
    let encryption = read_u16_be(rec0, 12);
    if encryption != 0 {
        return Err(BookError::DrmProtected {
            format: format_label,
            detail: format!("cifrado MOBI tipo {encryption} detectado"),
        });
    }

    let mut metadata = BookMetadata {
        title: fallback_name.to_owned(),
        ..Default::default()
    };
    let mut encoding_code = 65001u32;
    let mut huff_record_index = None;
    let mut huff_record_count = 0usize;
    let mut extra_data_flags = 0u32;

    if rec0.len() >= 132 && &rec0[16..20] == b"MOBI" {
        let header_len = read_u32_be(rec0, 20) as usize;
        encoding_code = read_u32_be(rec0, 28);
        let full_name_offset = read_u32_be(rec0, 84) as usize;
        let full_name_len = read_u32_be(rec0, 88) as usize;
        if full_name_offset > 0 && full_name_offset + full_name_len <= rec0.len() {
            let title = decode_mobi_bytes(
                &rec0[full_name_offset..full_name_offset + full_name_len],
                encoding_code,
            );
            if !title.trim().is_empty() {
                metadata.title = title.trim().to_owned();
            }
        }
        if rec0.len() >= 120 {
            let huff_idx = read_u32_be(rec0, 112);
            let huff_cnt = read_u32_be(rec0, 116);
            if huff_idx != 0 && huff_idx != u32::MAX && huff_cnt >= 2 {
                huff_record_index = Some(huff_idx as usize);
                huff_record_count = huff_cnt as usize;
            }
        }
        if rec0.len() >= 244 && header_len >= 228 {
            extra_data_flags = read_u32_be(rec0, 240);
        }
        let exth_flags = read_u32_be(rec0, 128);
        if (exth_flags & 0x40) != 0 {
            let exth_offset = 16 + header_len;
            if exth_offset + 12 <= rec0.len() && &rec0[exth_offset..exth_offset + 4] == b"EXTH" {
                parse_exth(&rec0[exth_offset..], encoding_code, &mut metadata);
            }
        }
    }

    Ok(MobiHeaderInfo {
        compression,
        text_record_count,
        encoding_code,
        metadata,
        huff_record_index,
        huff_record_count,
        extra_data_flags,
    })
}

pub fn decode_mobi_bytes(bytes: &[u8], encoding_code: u32) -> String {
    match encoding_code {
        1252 => decode_cp1252(bytes),
        65001 => String::from_utf8_lossy(bytes).into_owned(),
        _ => decode_text_auto(bytes),
    }
}

pub fn strip_trailing_entries(mut data: &[u8], extra_flags: u32) -> &[u8] {
    let mut flags = extra_flags >> 1;
    while flags != 0 {
        if (flags & 1) != 0 {
            let trail_len = read_backwards_vwi(data);
            if trail_len == 0 || trail_len > data.len() {
                break;
            }
            data = &data[..data.len() - trail_len];
        }
        flags >>= 1;
    }
    if (extra_flags & 1) != 0 && !data.is_empty() {
        let multibyte = ((data[data.len() - 1] & 0x03) + 1) as usize;
        if multibyte < data.len() {
            data = &data[..data.len() - multibyte];
        }
    }
    data
}

fn read_backwards_vwi(data: &[u8]) -> usize {
    let mut value = 0usize;
    let mut shift = 0u32;
    for &b in data.iter().rev().take(4) {
        value |= ((b & 0x7F) as usize) << shift;
        if (b & 0x80) != 0 {
            return value;
        }
        shift += 7;
    }
    0
}

fn parse_exth(exth: &[u8], encoding_code: u32, metadata: &mut BookMetadata) {
    let record_count = read_u32_be(exth, 8) as usize;
    let mut pos = 12usize;
    for _ in 0..record_count {
        if pos + 8 > exth.len() {
            break;
        }
        let rec_type = read_u32_be(exth, pos);
        let rec_len = read_u32_be(exth, pos + 4) as usize;
        if rec_len < 8 || pos + rec_len > exth.len() {
            break;
        }
        let val = decode_mobi_bytes(&exth[pos + 8..pos + rec_len], encoding_code);
        let trimmed = val.trim().to_owned();
        if !trimmed.is_empty() {
            match rec_type {
                100 => metadata.author = Some(trimmed),
                101 => metadata.publisher = Some(trimmed),
                103 => metadata.description = Some(trimmed),
                503 => metadata.title = trimmed,
                524 => metadata.language = Some(trimmed),
                _ => {}
            }
        }
        pos += rec_len;
    }
}

pub fn read_u16_be(data: &[u8], offset: usize) -> u16 {
    u16::from_be_bytes([data[offset], data[offset + 1]])
}

pub fn read_u32_be(data: &[u8], offset: usize) -> u32 {
    u32::from_be_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ])
}
