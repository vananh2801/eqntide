"""Build MS-CFB v3 containers for the Word and PowerPoint VBA streams."""

import math
import struct

from cfb_entries import (
    _ENDOFCHAIN, _FREESECT, _FATSECT, _SECTOR_SIZE,
    _MINI_SECTOR_SIZE, _MINI_CUTOFF, _FAT_PER_SECTOR, _cfb_empty_entry,
)


def build_vba_ole2(streams, directory_tree, dir_sectors):
    """Pack ordered streams using the host's CFB directory tree."""
    small = [path for path in streams if len(streams[path]) < _MINI_CUTOFF]
    large = [path for path in streams if len(streams[path]) >= _MINI_CUTOFF]

    info: dict[str, tuple[int, int]] = {}  # Path to (start sector, size).

    mini_stream = bytearray()
    mini_fat = bytearray()
    for path in small:
        data = streams[path]
        start_mini = len(mini_stream) // _MINI_SECTOR_SIZE
        info[path] = (start_mini, len(data))
        mini_stream += data
        mini_stream += b"\x00" * ((-len(mini_stream)) % _MINI_SECTOR_SIZE)
        mini_count = max(1, math.ceil(len(data) / _MINI_SECTOR_SIZE))
        for idx in range(mini_count - 1):
            mini_fat += struct.pack("<I", start_mini + idx + 1)
        mini_fat += struct.pack("<I", _ENDOFCHAIN)

    ms_logical = len(mini_stream)
    mini_stream += b"\x00" * ((-len(mini_stream)) % _SECTOR_SIZE)
    ms_sectors = len(mini_stream) // _SECTOR_SIZE if mini_stream else 0
    mfat_sectors = max(1, math.ceil(len(mini_fat) / _SECTOR_SIZE))
    while len(mini_fat) < mfat_sectors * _SECTOR_SIZE:
        mini_fat += struct.pack("<I", _FREESECT)

    large_blobs = {
        path: streams[path] + b"\x00" * ((-len(streams[path])) % _SECTOR_SIZE)
        for path in large
    }
    large_total = sum(len(blob) // _SECTOR_SIZE for blob in large_blobs.values())

    fat_sectors = 1
    while True:
        total = fat_sectors + dir_sectors + mfat_sectors + ms_sectors + large_total
        if math.ceil(total / _FAT_PER_SECTOR) <= fat_sectors:
            break
        fat_sectors += 1

    dir_start = fat_sectors
    mfat_start = dir_start + dir_sectors
    ms_start = mfat_start + mfat_sectors
    next_sector = ms_start + ms_sectors
    for path in large:
        info[path] = (next_sector, len(streams[path]))
        next_sector += len(large_blobs[path]) // _SECTOR_SIZE

    fat = bytearray()
    for _ in range(fat_sectors):
        fat += struct.pack("<I", _FATSECT)
    for idx in range(dir_sectors - 1):
        fat += struct.pack("<I", dir_start + idx + 1)
    fat += struct.pack("<I", _ENDOFCHAIN)
    for idx in range(mfat_sectors - 1):
        fat += struct.pack("<I", mfat_start + idx + 1)
    fat += struct.pack("<I", _ENDOFCHAIN)
    if ms_sectors > 0:
        for idx in range(ms_sectors - 1):
            fat += struct.pack("<I", ms_start + idx + 1)
        fat += struct.pack("<I", _ENDOFCHAIN)
    for path in large:
        start_sector, _ = info[path]
        sector_count = len(large_blobs[path]) // _SECTOR_SIZE
        for idx in range(sector_count - 1):
            fat += struct.pack("<I", start_sector + idx + 1)
        fat += struct.pack("<I", _ENDOFCHAIN)
    while len(fat) < fat_sectors * _SECTOR_SIZE:
        fat += struct.pack("<I", _FREESECT)

    entries = directory_tree(info, ms_start if ms_sectors else _ENDOFCHAIN, ms_logical)
    while len(entries) < dir_sectors * _SECTOR_SIZE:
        entries += _cfb_empty_entry()

    header = bytearray(512)
    header[0:8] = b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1"
    struct.pack_into("<H", header, 24, 0x003E)
    struct.pack_into("<H", header, 26, 0x0003)
    struct.pack_into("<H", header, 28, 0xFFFE)
    struct.pack_into("<H", header, 30, 9)
    struct.pack_into("<H", header, 32, 6)
    struct.pack_into("<I", header, 44, fat_sectors)
    struct.pack_into("<I", header, 48, dir_start)
    struct.pack_into("<I", header, 56, _MINI_CUTOFF)
    struct.pack_into("<I", header, 60, mfat_start)
    struct.pack_into("<I", header, 64, mfat_sectors)
    struct.pack_into("<I", header, 68, _ENDOFCHAIN)
    struct.pack_into("<I", header, 72, 0)
    for idx in range(min(fat_sectors, 109)):
        struct.pack_into("<I", header, 76 + idx * 4, idx)
    for idx in range(fat_sectors, 109):
        struct.pack_into("<I", header, 76 + idx * 4, _FREESECT)

    out = bytearray(header) + fat + entries + mini_fat + mini_stream
    for path in large:
        out += large_blobs[path]
    return bytes(out)
