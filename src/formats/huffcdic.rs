use crate::container::palmdb::{read_u16_be, read_u32_be};
use crate::model::BookError;

pub(crate) struct HuffCdicDecoder<'a> {
    dict1: Vec<u32>,
    mincodes: [u32; 33],
    maxcodes: [u32; 33],
    cdics: Vec<&'a [u8]>,
    entry_bits: u32,
}

impl<'a> HuffCdicDecoder<'a> {
    pub(crate) fn parse(
        records: &[&'a [u8]],
        huff_idx: usize,
        huff_count: usize,
        label: &'static str,
    ) -> Result<Self, BookError> {
        let huff = *records
            .get(huff_idx)
            .ok_or_else(|| BookError::ParseFailure {
                format: label,
                detail: "índice de registro HUFF fuera de rango".to_owned(),
            })?;
        if huff.len() < 24 || &huff[0..4] != b"HUFF" {
            return Err(BookError::ParseFailure {
                format: label,
                detail: "cabecera HUFF inválida".to_owned(),
            });
        }
        let off1 = read_u32_be(huff, 8) as usize;
        let off2 = read_u32_be(huff, 12) as usize;
        if off1 + 1024 > huff.len() || off2 + 256 > huff.len() {
            return Err(BookError::ParseFailure {
                format: label,
                detail: "tablas HUFF truncadas".to_owned(),
            });
        }
        let dict1 = (0..256).map(|i| read_u32_be(huff, off1 + i * 4)).collect();
        let mut mincodes = [0u32; 33];
        let mut maxcodes = [0u32; 33];
        for len in 1..=32usize {
            let min_raw = read_u32_be(huff, off2 + (len - 1) * 8);
            let max_raw = read_u32_be(huff, off2 + (len - 1) * 8 + 4);
            mincodes[len] = min_raw.checked_shl((32 - len) as u32).unwrap_or(0);
            maxcodes[len] = max_raw;
        }
        let end_cdic = (huff_idx + huff_count).min(records.len());
        let cdics = records[huff_idx + 1..end_cdic].to_vec();
        let first_cdic = *cdics.first().ok_or_else(|| BookError::ParseFailure {
            format: label,
            detail: "falta registro CDIC".to_owned(),
        })?;
        if first_cdic.len() < 16 || &first_cdic[0..4] != b"CDIC" {
            return Err(BookError::ParseFailure {
                format: label,
                detail: "cabecera CDIC inválida".to_owned(),
            });
        }
        let entry_bits = read_u32_be(first_cdic, 12).min(31);
        Ok(Self {
            dict1,
            mincodes,
            maxcodes,
            cdics,
            entry_bits,
        })
    }

    pub(crate) fn decompress(
        &self,
        input: &[u8],
        out: &mut Vec<u8>,
        label: &'static str,
    ) -> Result<(), BookError> {
        self.decode_bitstream(input, out, 0, label)
    }

    fn decode_bitstream(
        &self,
        input: &[u8],
        out: &mut Vec<u8>,
        depth: u8,
        label: &'static str,
    ) -> Result<(), BookError> {
        if depth > 32 {
            return Err(BookError::ParseFailure {
                format: label,
                detail: "recursión excesiva en diccionario CDIC".to_owned(),
            });
        }
        let mut bits_left = input.len() * 8;
        let mut bit_pos = 0usize;
        while bits_left > 0 {
            let x = read_be_bits32(input, bit_pos);
            let t1 = self.dict1[(x >> 24) as usize];
            let mut codelen = (t1 & 0x1F) as usize;
            let term = (t1 & 0x80) != 0;
            let mut maxcode = t1 >> 8;

            if !term {
                if codelen == 0 {
                    codelen = 9;
                }
                while codelen < 32 && x < self.mincodes[codelen] {
                    codelen += 1;
                }
                maxcode = self.maxcodes[codelen];
            }
            if codelen == 0 || codelen > bits_left {
                break;
            }
            let code = if codelen == 32 {
                x
            } else {
                x >> (32 - codelen)
            };
            let slice = maxcode.saturating_sub(code) as usize;
            bit_pos += codelen;
            bits_left -= codelen;
            self.emit_slice(slice, out, depth, label)?;
        }
        Ok(())
    }

    fn emit_slice(
        &self,
        slice: usize,
        out: &mut Vec<u8>,
        depth: u8,
        label: &'static str,
    ) -> Result<(), BookError> {
        let mask = (1usize << self.entry_bits) - 1;
        let cdic_idx = slice >> self.entry_bits;
        let entry_idx = slice & mask;
        let cdic = *self
            .cdics
            .get(cdic_idx)
            .ok_or_else(|| BookError::ParseFailure {
                format: label,
                detail: "índice CDIC fuera de rango".to_owned(),
            })?;
        let off_pos = 16 + entry_idx * 2;
        if off_pos + 2 > cdic.len() {
            return Err(BookError::ParseFailure {
                format: label,
                detail: "tabla de offsets CDIC truncada".to_owned(),
            });
        }
        let phrase_off = 16 + read_u16_be(cdic, off_pos) as usize;
        if phrase_off + 2 > cdic.len() {
            return Err(BookError::ParseFailure {
                format: label,
                detail: "entrada CDIC fuera de rango".to_owned(),
            });
        }
        let blen = read_u16_be(cdic, phrase_off);
        let len = (blen & 0x7FFF) as usize;
        let payload = cdic
            .get(phrase_off + 2..phrase_off + 2 + len)
            .ok_or_else(|| BookError::ParseFailure {
                format: label,
                detail: "texto CDIC truncado".to_owned(),
            })?;
        if (blen & 0x8000) != 0 {
            out.extend_from_slice(payload);
        } else {
            self.decode_bitstream(payload, out, depth + 1, label)?;
        }
        Ok(())
    }
}

fn read_be_bits32(data: &[u8], bit_pos: usize) -> u32 {
    let byte_idx = bit_pos / 8;
    let bit_off = bit_pos % 8;
    let mut val = 0u64;
    for k in 0..5 {
        val = (val << 8) | (*data.get(byte_idx + k).unwrap_or(&0) as u64);
    }
    ((val >> (8 - bit_off)) & 0xFFFF_FFFF) as u32
}
