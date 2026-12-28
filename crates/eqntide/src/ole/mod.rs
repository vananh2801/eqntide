//! Minimal OLE Compound File Binary (CFB v3, 512-byte sectors) writer and reader,
//! plus WMF MathType comment extractor.
//!
//! Produces the same container layout MathType itself writes for an equation:
//! four streams (`\x01Ole`, `\x01CompObj`, `\x03ObjInfo`, `Equation Native`),
//! small streams stored in the mini-stream, and the MathType root CLSID
//! `{0002CE03-0000-0000-C000-000000000046}`. The three auxiliary streams are
//! byte-for-byte copies from a genuine MathType 5 file.
//!
//! Also provides [`extract_mtef_from_ole`] and [`extract_mtef_from_wmf`] for the
//! reverse pipeline (MathType OLE / WMF → MTEF → MathML → OMML).
//!
//! Reference: \[MS-CFB\] <https://docs.microsoft.com/en-us/openspecs/windows_protocols/ms-cfb>

mod metafile;
mod reader;
mod writer;

pub use metafile::{extract_mtef_from_emf, extract_mtef_from_wmf};
pub use reader::{extract_mtef_from_ole, read_ole_stream};
pub use writer::make_ole;

pub(crate) use metafile::{repair_legacy_metafile_mtef, WMF_SIGNATURE};

/// CFB signature.
pub(crate) const MAGIC: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
/// ProgID MathType registers for its equation objects.
pub(crate) const PROG_ID: &str = "Equation.DSMT4";

/// Known MathType and legacy Equation Editor object identifiers.
pub(crate) const MATHTYPE_PROG_IDS: &[&str] = &[PROG_ID, "Equation.3", "Equation.2"];
/// Known stream names in MathType OLE containers.
pub(crate) const MTEF_STREAM_NAMES: &[&str] = &["Equation Native", "EquationNative", "Equation"];

/// Sector size in bytes.
const SECTOR: usize = 512;
/// Mini-sector size in bytes.
const MINI_SECTOR: usize = 64;
/// Unused FAT entry / "no stream" directory id.
const FREESECT: u32 = 0xFFFF_FFFF;
/// End of a sector chain.
const ENDOFCHAIN: u32 = 0xFFFF_FFFE;
/// Sector holding the FAT itself.
const FATSECT: u32 = 0xFFFF_FFFD;
/// Sector holding a DIFAT sector.
const DIFSECT: u32 = 0xFFFF_FFFC;
/// Streams smaller than this live in the mini-stream.
const MINI_CUTOFF: usize = 4096;
/// [MS-CFB] v3 header size, which is also one regular sector.
const CFB_V3_HEADER_SIZE: usize = 512;
/// [MS-CFB] v3 directory-entry size.
const CFB_DIRECTORY_ENTRY_SIZE: usize = 128;
/// [MS-CFB] header DIFAT capacity before DIFAT sectors are required.
const CFB_HEADER_DIFAT_ENTRIES: usize = 109;
/// [MS-CFB] v3 sector-shift value for 512-byte regular sectors.
const CFB_V3_SECTOR_SHIFT: u16 = 9;
/// [MS-CFB] mini-sector-shift value for 64-byte mini sectors.
const CFB_MINI_SECTOR_SHIFT: u16 = 6;

const MAX_MTEF_BYTES: usize = 4 * 1024 * 1024;

fn put_u16(buf: &mut [u8], off: usize, value: u16) {
    buf[off..off + 2].copy_from_slice(&value.to_le_bytes());
}

fn put_u32(buf: &mut [u8], off: usize, value: u32) {
    buf[off..off + 4].copy_from_slice(&value.to_le_bytes());
}

fn get_u16(buf: &[u8], off: usize) -> Option<u16> {
    let bytes = buf.get(off..off + 2)?;
    Some(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn get_u32(buf: &[u8], off: usize) -> Option<u32> {
    let bytes = buf.get(off..off + 4)?;
    Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

#[cfg(test)]
mod legacy_preview_tests;
#[cfg(test)]
mod tests;
