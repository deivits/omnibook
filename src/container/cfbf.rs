use crate::encoding::decode_utf16_le;
use crate::model::BookError;

const CFBF_MAGIC: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
const ENDOFCHAIN: u32 = 0xFFFF_FFFE;
const FREESECT: u32 = 0xFFFF_FFFF;

#[derive(Debug, Clone)]
struct DirEntry {
    name: String,
    obj_type: u8,
    start_sector: u32,
    stream_size: usize,
}

pub struct CfbfFile<'a> {
    data: &'a [u8],
    sector_size: usize,
    mini_sector_size: usize,
    mini_cutoff: usize,
    fat: Vec<u32>,
    mini_fat: Vec<u32>,
    mini_stream: Vec<u8>,
    entries: Vec<DirEntry>,
}

pub fn is_cfbf_bytes(data: &[u8]) -> bool {
    data.len() >= 8 && data[..8] == CFBF_MAGIC
}

impl<'a> CfbfFile<'a> {
    pub fn parse(data: &'a [u8], format_label: &'static str) -> Result<Self, BookError> {
        if data.len() < 512 || !is_cfbf_bytes(data) {
            return Err(BookError::CorruptArchive {
                format: format_label,
                detail: "cabecera OLE2/CFBF inválida".to_owned(),
            });
        }
        let sector_shift = read_u16_le(data, 30);
        let mini_shift = read_u16_le(data, 32);
        let sector_size = 1usize
            .checked_shl(sector_shift as u32)
            .filter(|&s| s == 512 || s == 4096)
            .ok_or_else(|| BookError::CorruptArchive {
                format: format_label,
                detail: format!("tamaño de sector CFBF inválido (shift {sector_shift})"),
            })?;
        let mini_sector_size = 1usize
            .checked_shl(mini_shift as u32)
            .filter(|&s| s >= 16 && s <= sector_size)
            .unwrap_or(64);

        let dir_start = read_u32_le(data, 48);
        let mini_cutoff = read_u32_le(data, 56) as usize;
        let mini_fat_start = read_u32_le(data, 60);
        let mut difat_next = read_u32_le(data, 68);
        let difat_count = read_u32_le(data, 72);

        let mut fat_sectors = Vec::new();
        for i in 0..109 {
            let sec = read_u32_le(data, 76 + i * 4);
            if sec != FREESECT && sec != ENDOFCHAIN {
                fat_sectors.push(sec);
            }
        }
        let mut remaining_difat = difat_count.min(1024);
        while difat_next != ENDOFCHAIN && difat_next != FREESECT && remaining_difat > 0 {
            remaining_difat -= 1;
            let Some(sec_bytes) = sector_slice(data, difat_next, sector_size) else {
                break;
            };
            let entries_in_sec = (sector_size / 4).saturating_sub(1);
            for i in 0..entries_in_sec {
                let sec = read_u32_le(sec_bytes, i * 4);
                if sec != FREESECT && sec != ENDOFCHAIN {
                    fat_sectors.push(sec);
                }
            }
            difat_next = read_u32_le(sec_bytes, entries_in_sec * 4);
        }

        let mut fat = Vec::with_capacity(fat_sectors.len() * (sector_size / 4));
        for sec in fat_sectors {
            if let Some(sec_bytes) = sector_slice(data, sec, sector_size) {
                for chunk in sec_bytes.chunks_exact(4) {
                    fat.push(u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
                }
            }
        }

        let dir_bytes = read_chain(data, &fat, dir_start, sector_size, usize::MAX);
        let mut entries = Vec::new();
        for chunk in dir_bytes.chunks_exact(128) {
            let obj_type = chunk[66];
            if obj_type == 0 {
                continue;
            }
            let name_bytes_len = (read_u16_le(chunk, 64) as usize).min(64);
            let name = decode_utf16_le(&chunk[..name_bytes_len.saturating_sub(2)]);
            let start_sector = read_u32_le(chunk, 116);
            let stream_size = read_u32_le(chunk, 120) as usize;
            entries.push(DirEntry {
                name,
                obj_type,
                start_sector,
                stream_size,
            });
        }

        let mini_fat_bytes = if mini_fat_start != ENDOFCHAIN && mini_fat_start != FREESECT {
            read_chain(data, &fat, mini_fat_start, sector_size, usize::MAX)
        } else {
            Vec::new()
        };
        let mini_fat: Vec<u32> = mini_fat_bytes
            .chunks_exact(4)
            .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect();

        let mini_stream = entries
            .iter()
            .find(|e| e.obj_type == 5)
            .map(|root| read_chain(data, &fat, root.start_sector, sector_size, root.stream_size))
            .unwrap_or_default();

        Ok(Self {
            data,
            sector_size,
            mini_sector_size,
            mini_cutoff,
            fat,
            mini_fat,
            mini_stream,
            entries,
        })
    }

    pub fn read_stream(&self, name: &str) -> Option<Vec<u8>> {
        let entry = self
            .entries
            .iter()
            .find(|e| e.obj_type == 2 && e.name.eq_ignore_ascii_case(name))?;
        if entry.stream_size == 0 {
            return Some(Vec::new());
        }
        if entry.stream_size < self.mini_cutoff && !self.mini_stream.is_empty() {
            Some(self.read_mini_chain(entry.start_sector, entry.stream_size))
        } else {
            Some(read_chain(
                self.data,
                &self.fat,
                entry.start_sector,
                self.sector_size,
                entry.stream_size,
            ))
        }
    }

    fn read_mini_chain(&self, start: u32, max_len: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(max_len.min(self.mini_stream.len()));
        let mut cur = start;
        let mut steps = 0usize;
        while cur != ENDOFCHAIN && cur != FREESECT && out.len() < max_len && steps < 100_000 {
            steps += 1;
            let off = (cur as usize).saturating_mul(self.mini_sector_size);
            let end = (off + self.mini_sector_size).min(self.mini_stream.len());
            if off >= self.mini_stream.len() {
                break;
            }
            let take = (max_len - out.len()).min(end - off);
            out.extend_from_slice(&self.mini_stream[off..off + take]);
            cur = self
                .mini_fat
                .get(cur as usize)
                .copied()
                .unwrap_or(ENDOFCHAIN);
        }
        out
    }
}

fn sector_slice(data: &[u8], sector: u32, sector_size: usize) -> Option<&[u8]> {
    let offset = (sector as usize).checked_add(1)?.checked_mul(sector_size)?;
    let end = offset.checked_add(sector_size)?;
    data.get(offset..end)
}

fn read_chain(
    data: &[u8],
    fat: &[u32],
    start: u32,
    sector_size: usize,
    max_len: usize,
) -> Vec<u8> {
    let mut out = Vec::new();
    let mut cur = start;
    let mut steps = 0usize;
    while cur != ENDOFCHAIN && cur != FREESECT && out.len() < max_len && steps < 100_000 {
        steps += 1;
        let Some(slice) = sector_slice(data, cur, sector_size) else {
            break;
        };
        let take = (max_len - out.len()).min(slice.len());
        out.extend_from_slice(&slice[..take]);
        cur = fat.get(cur as usize).copied().unwrap_or(ENDOFCHAIN);
    }
    out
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
