//! Read compound-file allocation tables and extract MathType streams.

use super::{
    get_u16, get_u32, CFB_DIRECTORY_ENTRY_SIZE, CFB_HEADER_DIFAT_ENTRIES, DIFSECT, ENDOFCHAIN,
    MAGIC, MTEF_STREAM_NAMES, SECTOR,
};

const MAX_CFB_MINI_CUTOFF: usize = 65_536;

/// Extract a named stream from an OLE2 Compound File Binary (`data`).
pub fn read_ole_stream(data: &[u8], target_names: &[&str]) -> Option<Vec<u8>> {
    CfbReader::parse(data)?.read_stream(target_names)
}

/// Extract the MTEF byte stream from a MathType OLE compound file.
pub fn extract_mtef_from_ole(ole_data: &[u8]) -> Option<Vec<u8>> {
    let raw = read_ole_stream(ole_data, MTEF_STREAM_NAMES)?;
    strip_eqn_ole_header(&raw).map(<[u8]>::to_vec)
}

struct DirItem {
    name: String,
    entry_type: u8,
    start_sect: u32,
    size: usize,
}

/// Parsed CFB header fields needed to locate the allocation tables and streams.
struct CfbHeader {
    sector_size: usize,
    mini_sector_size: usize,
    first_dir_sect: u32,
    mini_cutoff: usize,
    first_minifat_sect: u32,
    num_minifat_sects: usize,
    first_difat_sect: u32,
    num_difat_sects: usize,
}

impl CfbHeader {
    fn parse(data: &[u8]) -> Option<Self> {
        if data.len() < SECTOR || data.get(0..8)? != MAGIC {
            return None;
        }

        let sector_shift = get_u16(data, 30)? as usize;
        let mini_shift = get_u16(data, 32)? as usize;
        if !(7..=16).contains(&sector_shift) || !(4..=sector_shift).contains(&mini_shift) {
            return None;
        }
        let sector_size = 1usize << sector_shift;
        let mini_cutoff = get_u32(data, 56)? as usize;
        if mini_cutoff > MAX_CFB_MINI_CUTOFF {
            return None;
        }

        Some(Self {
            sector_size,
            mini_sector_size: 1usize << mini_shift,
            first_dir_sect: get_u32(data, 48)?,
            mini_cutoff,
            first_minifat_sect: get_u32(data, 60)?,
            num_minifat_sects: get_u32(data, 64)? as usize,
            first_difat_sect: get_u32(data, 68)?,
            num_difat_sects: get_u32(data, 72)? as usize,
        })
    }
}

struct CfbReader<'a> {
    data: &'a [u8],
    header: CfbHeader,
    fat: Vec<u32>,
}

impl<'a> CfbReader<'a> {
    fn parse(data: &'a [u8]) -> Option<Self> {
        let header = CfbHeader::parse(data)?;
        let fat_sects = collect_fat_sector_ids(data, &header)?;
        let fat = collect_fat(data, header.sector_size, &fat_sects);
        Some(Self { data, header, fat })
    }

    fn directory_entries(&self) -> Vec<DirItem> {
        let bytes = read_chain(
            self.data,
            self.header.sector_size,
            &self.fat,
            self.header.first_dir_sect,
            None,
        );
        parse_directory_entries(&bytes)
    }

    fn read_regular_stream(&self, stream: &DirItem) -> Vec<u8> {
        read_chain(
            self.data,
            self.header.sector_size,
            &self.fat,
            stream.start_sect,
            Some(stream.size),
        )
    }

    fn mini_fat(&self) -> Vec<u32> {
        if self.header.first_minifat_sect >= DIFSECT || self.header.num_minifat_sects == 0 {
            return Vec::new();
        }
        let bytes = read_chain(
            self.data,
            self.header.sector_size,
            &self.fat,
            self.header.first_minifat_sect,
            Some(
                self.header
                    .num_minifat_sects
                    .saturating_mul(self.header.sector_size),
            ),
        );
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|entry| u32::from_le_bytes(*entry))
            .collect()
    }

    fn read_mini_stream(&self, root: &DirItem, stream: &DirItem) -> Option<Vec<u8>> {
        let mini_stream = self.read_regular_stream(root);
        read_mini_chain(
            &mini_stream,
            self.header.mini_sector_size,
            &self.mini_fat(),
            stream,
        )
    }

    fn read_stream(&self, target_names: &[&str]) -> Option<Vec<u8>> {
        let entries = self.directory_entries();
        let root = entries.iter().find(|entry| entry.entry_type == 5)?;
        let target = target_names.iter().find_map(|&candidate| {
            entries
                .iter()
                .find(|entry| entry.entry_type == 2 && entry.name.eq_ignore_ascii_case(candidate))
        })?;

        if target.size == 0 {
            return Some(Vec::new());
        }
        if target.size >= self.header.mini_cutoff {
            return Some(self.read_regular_stream(target));
        }
        self.read_mini_stream(root, target)
    }
}

fn read_sector(data: &[u8], sector_size: usize, sect: u32) -> Option<&[u8]> {
    let off = (sect as usize).checked_add(1)?.checked_mul(sector_size)?;
    data.get(off..off.checked_add(sector_size)?)
}

fn read_chain(
    data: &[u8],
    sector_size: usize,
    fat: &[u32],
    start_sect: u32,
    max_bytes: Option<usize>,
) -> Vec<u8> {
    let mut out = Vec::new();
    let mut cur = start_sect;
    let total_file_sectors = data.len() / sector_size;
    let max_sectors = fat.len().min(total_file_sectors).max(1);
    let mut visited = std::collections::HashSet::new();
    let mut steps = 0;
    while cur < DIFSECT && steps < max_sectors && visited.insert(cur) {
        let Some(slice) = read_sector(data, sector_size, cur) else {
            break;
        };
        out.extend_from_slice(slice);
        if let Some(limit) = max_bytes {
            if out.len() >= limit {
                out.truncate(limit);
                return out;
            }
        }
        cur = fat.get(cur as usize).copied().unwrap_or(ENDOFCHAIN);
        steps += 1;
    }
    if let Some(limit) = max_bytes {
        if out.len() > limit {
            out.truncate(limit);
        }
    }
    out
}

fn read_mini_chain(
    mini_stream: &[u8],
    mini_sector_size: usize,
    minifat: &[u32],
    target: &DirItem,
) -> Option<Vec<u8>> {
    let bounded_size = target.size.min(mini_stream.len());
    let mut out = Vec::with_capacity(bounded_size);
    let mut cur = target.start_sect;
    let total_mini_sectors = mini_stream.len() / mini_sector_size + 1;
    let max_steps = minifat.len().min(total_mini_sectors).max(1);
    let mut visited = std::collections::HashSet::new();
    let mut steps = 0;
    while cur < DIFSECT && steps < max_steps && out.len() < bounded_size && visited.insert(cur) {
        let off = (cur as usize).checked_mul(mini_sector_size)?;
        let end = (off + mini_sector_size).min(mini_stream.len());
        if off >= mini_stream.len() {
            break;
        }
        out.extend_from_slice(&mini_stream[off..end]);
        cur = minifat.get(cur as usize).copied().unwrap_or(ENDOFCHAIN);
        steps += 1;
    }
    if out.len() > bounded_size {
        out.truncate(bounded_size);
    }
    Some(out)
}

fn parse_directory_entries(dir_bytes: &[u8]) -> Vec<DirItem> {
    let mut entries = Vec::new();
    for entry in dir_bytes.as_chunks::<CFB_DIRECTORY_ENTRY_SIZE>().0 {
        let name_len = get_u16(entry, 64).unwrap_or(0) as usize;
        let entry_type = entry[66];
        if entry_type == 0 || !(2..=64).contains(&name_len) {
            continue;
        }
        let u16_count = (name_len / 2).saturating_sub(1);
        let mut utf16 = Vec::with_capacity(u16_count);
        for i in 0..u16_count {
            if let Some(ch) = get_u16(entry, i * 2) {
                if ch == 0 {
                    break;
                }
                utf16.push(ch);
            }
        }
        entries.push(DirItem {
            name: String::from_utf16_lossy(&utf16),
            entry_type,
            start_sect: get_u32(entry, 116).unwrap_or(ENDOFCHAIN),
            size: get_u32(entry, 120).unwrap_or(0) as usize,
        });
    }
    entries
}

fn collect_fat_sector_ids(data: &[u8], header: &CfbHeader) -> Option<Vec<u32>> {
    let max_physical_sectors = data.len() / header.sector_size + 1;
    let mut visited_fat = std::collections::HashSet::new();
    let mut fat_sects = Vec::new();

    for i in 0..CFB_HEADER_DIFAT_ENTRIES {
        let sect = get_u32(data, 76 + i * 4)?;
        record_fat_sector_id(sect, max_physical_sectors, &mut visited_fat, &mut fat_sects);
    }

    let mut difat_sect = header.first_difat_sect;
    let max_difat = header.num_difat_sects.min(max_physical_sectors);
    let mut visited_difat = std::collections::HashSet::new();
    for _ in 0..max_difat {
        if difat_sect >= DIFSECT
            || fat_sects.len() >= max_physical_sectors
            || !visited_difat.insert(difat_sect)
        {
            break;
        }
        let Some(sector) = read_sector(data, header.sector_size, difat_sect) else {
            break;
        };
        let entries = header.sector_size / 4;
        for i in 0..entries.saturating_sub(1) {
            if let Some(sect) = get_u32(sector, i * 4) {
                record_fat_sector_id(sect, max_physical_sectors, &mut visited_fat, &mut fat_sects);
                if fat_sects.len() >= max_physical_sectors {
                    break;
                }
            }
        }
        difat_sect = get_u32(sector, (entries - 1) * 4).unwrap_or(ENDOFCHAIN);
    }
    Some(fat_sects)
}

fn record_fat_sector_id(
    sect: u32,
    max_physical_sectors: usize,
    visited_fat: &mut std::collections::HashSet<u32>,
    fat_sects: &mut Vec<u32>,
) {
    if sect < DIFSECT
        && (sect as usize) < max_physical_sectors
        && fat_sects.len() < max_physical_sectors
        && visited_fat.insert(sect)
    {
        fat_sects.push(sect);
    }
}

fn collect_fat(data: &[u8], sector_size: usize, fat_sects: &[u32]) -> Vec<u32> {
    let entries_per_sector = sector_size / 4;
    let capacity = fat_sects
        .len()
        .saturating_mul(entries_per_sector)
        .min(data.len() / 4 + entries_per_sector);
    let mut fat = Vec::with_capacity(capacity);
    for &sect in fat_sects {
        if let Some(sector) = read_sector(data, sector_size, sect) {
            for entry in sector.as_chunks::<4>().0 {
                fat.push(u32::from_le_bytes([entry[0], entry[1], entry[2], entry[3]]));
            }
        }
    }
    fat
}

/// Strip the 28-byte `EQNOLEFILEHDR` prefix from a raw `Equation Native` stream
/// and return the MTEF payload.
fn strip_eqn_ole_header(raw: &[u8]) -> Option<&[u8]> {
    if raw.len() < 28 {
        return None;
    }
    let cb_hdr = get_u16(raw, 0)?;
    let cb_object = get_u32(raw, 8)? as usize;
    if cb_hdr == 28 {
        let mtef = &raw[28..];
        if cb_object > 0 && cb_object <= mtef.len() {
            Some(&mtef[..cb_object])
        } else {
            Some(mtef)
        }
    } else if matches!(raw.first(), Some(3 | 5)) {
        Some(raw)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ole::{put_u16, put_u32};

    #[test]
    fn crafted_cfb_duplicate_difat_fat_sectors_cannot_amplify_memory() {
        // 3 x 64 KiB sectors: header (sector -1), sector 0 (FAT), sector 1 (DIFAT).
        // All 16,383 DIFAT entries point to sector 0; without deduplication this would
        // pre-allocate >1 GiB in `collect_fat`.
        let sector_size = 1usize << 16;
        let mut cfb = vec![0u8; sector_size * 3];
        cfb[0..8].copy_from_slice(&MAGIC);
        put_u16(&mut cfb, 30, 16); // sector_shift = 16 -> 64 KiB sectors
        put_u16(&mut cfb, 32, 6); // mini_shift = 6 -> 64 B mini sectors
        put_u32(&mut cfb, 48, 0); // first_dir_sect
        put_u32(&mut cfb, 56, 4096); // mini_cutoff
        put_u32(&mut cfb, 60, ENDOFCHAIN); // first_minifat_sect
        put_u32(&mut cfb, 68, 1); // first_difat_sect = sector 1
        put_u32(&mut cfb, 72, 1); // num_difat_sects = 1
        for i in 0..CFB_HEADER_DIFAT_ENTRIES {
            put_u32(&mut cfb, 76 + i * 4, 0);
        }
        let difat_off = sector_size * 2;
        let entries = sector_size / 4;
        for i in 0..(entries - 1) {
            put_u32(&mut cfb, difat_off + i * 4, 0);
        }
        put_u32(&mut cfb, difat_off + (entries - 1) * 4, ENDOFCHAIN);

        let header = CfbHeader::parse(&cfb).expect("parse header");
        let fat_sects = collect_fat_sector_ids(&cfb, &header).expect("collect FAT ids");
        assert_eq!(fat_sects, vec![0]);
        assert!(extract_mtef_from_ole(&cfb).is_none());
    }
}
