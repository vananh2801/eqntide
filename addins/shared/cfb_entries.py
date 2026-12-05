"""Common MS-CFB sector constants and directory-entry encoding. Host topology stays in each builder."""

import struct

_ENDOFCHAIN = 0xFFFFFFFE
_FREESECT = 0xFFFFFFFF
_FATSECT = 0xFFFFFFFD
_NOSTREAM = 0xFFFFFFFF
_SECTOR_SIZE = 512
_MINI_SECTOR_SIZE = 64
_MINI_CUTOFF = 4096
_FAT_PER_SECTOR = _SECTOR_SIZE // 4


def _cfb_dir_entry(
    name: str,
    etype: int,
    color: int = 1,
    left: int = _NOSTREAM,
    right: int = _NOSTREAM,
    child: int = _NOSTREAM,
    start: int = _ENDOFCHAIN,
    size: int = 0,
) -> bytes:
    entry = bytearray(128)
    u16 = name.encode("utf-16-le")
    entry[0 : len(u16)] = u16
    struct.pack_into("<H", entry, 64, len(u16) + 2)
    entry[66] = etype
    entry[67] = color
    struct.pack_into("<I", entry, 68, left)
    struct.pack_into("<I", entry, 72, right)
    struct.pack_into("<I", entry, 76, child)
    struct.pack_into("<I", entry, 116, start)
    struct.pack_into("<I", entry, 120, size)
    return bytes(entry)


def _cfb_empty_entry() -> bytes:
    entry = bytearray(128)
    struct.pack_into("<I", entry, 68, _NOSTREAM)
    struct.pack_into("<I", entry, 72, _NOSTREAM)
    struct.pack_into("<I", entry, 76, _NOSTREAM)
    struct.pack_into("<I", entry, 116, _ENDOFCHAIN)
    return bytes(entry)
