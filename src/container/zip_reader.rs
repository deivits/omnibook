use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use flate2::read::DeflateDecoder;

use crate::model::BookError;

const EOCD_SIG: [u8; 4] = [0x50, 0x4B, 0x05, 0x06];
const CD_SIG: [u8; 4] = [0x50, 0x4B, 0x01, 0x02];
const LOCAL_SIG: [u8; 4] = [0x50, 0x4B, 0x03, 0x04];

#[derive(Debug, Clone)]
struct ZipEntryMeta {
    name: String,
    compression: u16,
    compressed_size: usize,
    local_header_offset: usize,
}

pub struct ZipArchive<'a> {
    data: &'a [u8],
    entries: Vec<ZipEntryMeta>,
    by_name: HashMap<String, usize>,
}

pub fn is_zip_bytes(data: &[u8]) -> bool {
    data.len() >= 4
        && (data.starts_with(&LOCAL_SIG)
            || data.starts_with(&EOCD_SIG)
            || data.starts_with(&[0x50, 0x4B, 0x07, 0x08]))
}

struct ZipFileIndex {
    file: File,
    entries: Vec<ZipEntryMeta>,
    by_name: HashMap<String, usize>,
}

impl<'a> ZipArchive<'a> {
    pub fn parse(data: &'a [u8], format_label: &'static str) -> Result<Self, BookError> {
        let eocd_pos = find_eocd(data).ok_or_else(|| BookError::CorruptArchive {
            format: format_label,
            detail: "no se encontró el registro EOCD del archivo ZIP".to_owned(),
        })?;

        let cd_entries = read_u16_le(data, eocd_pos + 10) as usize;
        let cd_size = read_u32_le(data, eocd_pos + 12) as usize;
        let cd_offset = read_u32_le(data, eocd_pos + 16) as usize;

        if cd_offset.saturating_add(cd_size) > data.len() {
            return Err(BookError::CorruptArchive {
                format: format_label,
                detail: "directorio central ZIP fuera de rango".to_owned(),
            });
        }

        let (entries, by_name) = parse_central_directory(
            &data[cd_offset..cd_offset + cd_size],
            cd_entries,
            format_label,
        )?;
        Ok(Self {
            data,
            entries,
            by_name,
        })
    }

    /// Lists entry names directly from disk by reading only the EOCD and central directory.
    pub fn list_entries_from_file(
        path: &Path,
        format_label: &'static str,
    ) -> Result<Vec<String>, BookError> {
        let index = read_central_dir_from_file(path, format_label)?;
        Ok(index.entries.into_iter().map(|e| e.name).collect())
    }

    /// Reads and decompresses a single ZIP entry directly from disk without loading the archive.
    pub fn read_entry_from_file(
        path: &Path,
        name: &str,
        format_label: &'static str,
    ) -> Result<Vec<u8>, BookError> {
        let mut index = read_central_dir_from_file(path, format_label)?;
        let idx = lookup_entry(&index.entries, &index.by_name, name, format_label)?;
        let entry = &index.entries[idx];

        index
            .file
            .seek(SeekFrom::Start(entry.local_header_offset as u64))
            .map_err(|source| BookError::Io {
                path: path.to_path_buf(),
                source,
            })?;
        let mut local_hdr = [0u8; 30];
        index
            .file
            .read_exact(&mut local_hdr)
            .map_err(|_| BookError::CorruptArchive {
                format: format_label,
                detail: format!("cabecera local ZIP truncada para '{}'", entry.name),
            })?;
        if local_hdr[..4] != LOCAL_SIG {
            return Err(BookError::CorruptArchive {
                format: format_label,
                detail: format!("cabecera local ZIP inválida para '{}'", entry.name),
            });
        }
        let local_name_len = read_u16_le(&local_hdr, 26) as u64;
        let local_extra_len = read_u16_le(&local_hdr, 28) as u64;
        let skip = local_name_len.saturating_add(local_extra_len);
        if skip > 0 {
            index
                .file
                .seek(SeekFrom::Current(skip as i64))
                .map_err(|source| BookError::Io {
                    path: path.to_path_buf(),
                    source,
                })?;
        }
        let mut payload = vec![0u8; entry.compressed_size];
        index
            .file
            .read_exact(&mut payload)
            .map_err(|_| BookError::CorruptArchive {
                format: format_label,
                detail: format!("contenido comprimido truncado para '{}'", entry.name),
            })?;
        decompress_payload(entry.compression, &payload, &entry.name, format_label)
    }

    pub fn entry_names(&self) -> Vec<&str> {
        self.entries.iter().map(|e| e.name.as_str()).collect()
    }

    pub fn read_entry(&self, name: &str, format_label: &'static str) -> Result<Vec<u8>, BookError> {
        let idx = lookup_entry(&self.entries, &self.by_name, name, format_label)?;
        let entry = &self.entries[idx];
        let loc = entry.local_header_offset;
        if loc + 30 > self.data.len() || self.data[loc..loc + 4] != LOCAL_SIG {
            return Err(BookError::CorruptArchive {
                format: format_label,
                detail: format!("cabecera local ZIP inválida para '{}'", entry.name),
            });
        }
        let local_name_len = read_u16_le(self.data, loc + 26) as usize;
        let local_extra_len = read_u16_le(self.data, loc + 28) as usize;
        let payload_start = loc + 30 + local_name_len + local_extra_len;
        let payload_end = payload_start.saturating_add(entry.compressed_size);
        if payload_end > self.data.len() {
            return Err(BookError::CorruptArchive {
                format: format_label,
                detail: format!("contenido comprimido truncado para '{}'", entry.name),
            });
        }
        decompress_payload(
            entry.compression,
            &self.data[payload_start..payload_end],
            &entry.name,
            format_label,
        )
    }
}

fn read_central_dir_from_file(
    path: &Path,
    format_label: &'static str,
) -> Result<ZipFileIndex, BookError> {
    let mut file = File::open(path).map_err(|source| BookError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let file_len = file
        .metadata()
        .map_err(|source| BookError::Io {
            path: path.to_path_buf(),
            source,
        })?
        .len();
    let tail_len = file_len.min(65_557) as usize;
    file.seek(SeekFrom::Start(file_len - tail_len as u64))
        .map_err(|source| BookError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    let mut tail = vec![0u8; tail_len];
    file.read_exact(&mut tail).map_err(|source| BookError::Io {
        path: path.to_path_buf(),
        source,
    })?;

    let eocd_pos = find_eocd(&tail).ok_or_else(|| BookError::CorruptArchive {
        format: format_label,
        detail: "no se encontró el registro EOCD del archivo ZIP".to_owned(),
    })?;
    let cd_entries = read_u16_le(&tail, eocd_pos + 10) as usize;
    let cd_size = read_u32_le(&tail, eocd_pos + 12) as usize;
    let cd_offset = read_u32_le(&tail, eocd_pos + 16) as u64;

    if cd_offset.saturating_add(cd_size as u64) > file_len {
        return Err(BookError::CorruptArchive {
            format: format_label,
            detail: "directorio central ZIP fuera de rango".to_owned(),
        });
    }
    file.seek(SeekFrom::Start(cd_offset))
        .map_err(|source| BookError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    let mut cd_buf = vec![0u8; cd_size];
    file.read_exact(&mut cd_buf)
        .map_err(|source| BookError::Io {
            path: path.to_path_buf(),
            source,
        })?;

    let (entries, by_name) = parse_central_directory(&cd_buf, cd_entries, format_label)?;
    Ok(ZipFileIndex {
        file,
        entries,
        by_name,
    })
}

fn parse_central_directory(
    cd_data: &[u8],
    cd_entries: usize,
    format_label: &'static str,
) -> Result<(Vec<ZipEntryMeta>, HashMap<String, usize>), BookError> {
    let mut entries = Vec::with_capacity(cd_entries);
    let mut by_name = HashMap::with_capacity(cd_entries);
    let mut pos = 0usize;
    let cd_end = cd_data.len();

    while pos + 46 <= cd_end {
        if cd_data[pos..pos + 4] != CD_SIG {
            break;
        }
        let compression = read_u16_le(cd_data, pos + 10);
        let mut compressed_size = read_u32_le(cd_data, pos + 20) as usize;
        let name_len = read_u16_le(cd_data, pos + 28) as usize;
        let extra_len = read_u16_le(cd_data, pos + 30) as usize;
        let comment_len = read_u16_le(cd_data, pos + 32) as usize;
        let mut local_header_offset = read_u32_le(cd_data, pos + 42) as usize;

        let name_start = pos + 46;
        let name_end = name_start + name_len;
        let extra_end = name_end + extra_len;
        let next_pos = extra_end + comment_len;
        if next_pos > cd_end {
            return Err(BookError::CorruptArchive {
                format: format_label,
                detail: "entrada truncada en directorio central ZIP".to_owned(),
            });
        }

        if compressed_size == u32::MAX as usize || local_header_offset == u32::MAX as usize {
            parse_zip64_extra(
                &cd_data[name_end..extra_end],
                &mut compressed_size,
                &mut local_header_offset,
            );
        }

        let name = String::from_utf8_lossy(&cd_data[name_start..name_end]).into_owned();
        let idx = entries.len();
        by_name.insert(name.clone(), idx);
        entries.push(ZipEntryMeta {
            name,
            compression,
            compressed_size,
            local_header_offset,
        });
        pos = next_pos;
    }

    Ok((entries, by_name))
}

fn lookup_entry(
    entries: &[ZipEntryMeta],
    by_name: &HashMap<String, usize>,
    name: &str,
    format_label: &'static str,
) -> Result<usize, BookError> {
    let normalized = name.trim_start_matches("./").trim_start_matches('/');
    by_name
        .get(name)
        .or_else(|| by_name.get(normalized))
        .copied()
        .or_else(|| {
            entries
                .iter()
                .position(|e| e.name.eq_ignore_ascii_case(normalized))
        })
        .ok_or_else(|| BookError::CorruptArchive {
            format: format_label,
            detail: format!("falta la entrada '{name}' en el ZIP"),
        })
}

fn decompress_payload(
    compression: u16,
    payload: &[u8],
    entry_name: &str,
    format_label: &'static str,
) -> Result<Vec<u8>, BookError> {
    match compression {
        0 => Ok(payload.to_vec()),
        8 => {
            let mut decoder = DeflateDecoder::new(payload);
            let mut out = Vec::new();
            decoder
                .read_to_end(&mut out)
                .map_err(|err| BookError::CorruptArchive {
                    format: format_label,
                    detail: format!("fallo deflate en '{entry_name}': {err}"),
                })?;
            Ok(out)
        }
        method => Err(BookError::CorruptArchive {
            format: format_label,
            detail: format!("método de compresión ZIP no soportado ({method}) en '{entry_name}'"),
        }),
    }
}

fn find_eocd(data: &[u8]) -> Option<usize> {
    if data.len() < 22 {
        return None;
    }
    let min_pos = data.len().saturating_sub(65_557);
    let mut pos = data.len() - 22;
    loop {
        if data[pos..pos + 4] == EOCD_SIG {
            let comment_len = read_u16_le(data, pos + 20) as usize;
            if pos + 22 + comment_len == data.len() {
                return Some(pos);
            }
        }
        if pos == min_pos {
            return None;
        }
        pos -= 1;
    }
}

fn parse_zip64_extra(extra: &[u8], compressed_size: &mut usize, local_offset: &mut usize) {
    let mut i = 0;
    while i + 4 <= extra.len() {
        let header_id = read_u16_le(extra, i);
        let size = read_u16_le(extra, i + 2) as usize;
        let body_start = i + 4;
        let body_end = body_start + size;
        if body_end > extra.len() {
            break;
        }
        if header_id == 0x0001 {
            let body = &extra[body_start..body_end];
            let mut cursor = 0;
            if body.len() >= cursor + 8 {
                cursor += 8;
            }
            if *compressed_size == u32::MAX as usize && body.len() >= cursor + 8 {
                *compressed_size =
                    u64::from_le_bytes(body[cursor..cursor + 8].try_into().unwrap_or([0; 8]))
                        as usize;
                cursor += 8;
            }
            if *local_offset == u32::MAX as usize && body.len() >= cursor + 8 {
                *local_offset =
                    u64::from_le_bytes(body[cursor..cursor + 8].try_into().unwrap_or([0; 8]))
                        as usize;
            }
            break;
        }
        i = body_end;
    }
}

fn read_u16_le(data: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([data[offset], data[offset + 1]])
}

fn read_u32_le(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ])
}
