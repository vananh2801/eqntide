"""Shared VBA project references, source loading, and build verification."""

import importlib.util
import io
from pathlib import Path
import struct
import sys
import uuid


def find_build_dependencies():
    """Find VBA build packages, including per-user installs outside sys.path."""
    if all(importlib.util.find_spec(name) for name in ("ms_ovba", "olefile", "oletools")):
        return
    for site_dir in sorted(Path.home().glob(".local/lib/python*/site-packages"), reverse=True):
        if (site_dir / "ms_ovba").is_dir() and str(site_dir) not in sys.path:
            sys.path.insert(0, str(site_dir))


def add_common_references(project):
    """Register the shared stdole 2.0 and Office 2.0 type libraries."""
    from ms_ovba.Models.Entities.reference import Reference
    from ms_ovba.Models.Entities.reference_registered import ReferenceRegistered
    from ms_ovba.Models.Fields.libid_reference import LibidReference

    libraries = (
        ("stdole", "{00020430-0000-0000-C000-000000000046}",
         r"C:\Windows\System32\stdole2.tlb", "OLE Automation"),
        ("Office", "{2DF8D04C-5BFA-101B-BDE5-00AA0044DE52}",
         r"C:\Program Files\Common Files\Microsoft Shared\OFFICE16\MSO.DLL",
         "Microsoft Office 16.0 Object Library"),
    )
    for name, guid, path, description in libraries:
        library = LibidReference(uuid.UUID(guid), "2.0", "0", path, description)
        project.add_reference(Reference(ReferenceRegistered(library), name))


def read_vba_source(path):
    """Read ASCII VBA source and normalize it to the CRLF required by MS-OVBA."""
    source = path.read_bytes()
    try:
        source.decode("ascii")
    except UnicodeDecodeError as error:
        raise ValueError(f"{path} contains non-ASCII byte at offset {error.start}") from error
    return source.replace(b"\r\n", b"\n").replace(b"\n", b"\r\n")


def verify_vba_ole2(container, streams, compressed_sources):
    """Check the stream tree and round-trip the VBA sources through independent readers."""
    import olefile
    from oletools.olevba import decompress_stream

    with olefile.OleFileIO(io.BytesIO(container)) as ole:
        for name, expected in streams.items():
            assert ole.exists(name), f"Missing {name} stream"
            actual = ole.openstream(name).read()
            assert actual == expected, f"{name} stream mismatch"
            if name in compressed_sources:
                assert decompress_stream(actual) == compressed_sources[name], f"{name} decompression mismatch"
    assert compressed_sources["VBA/dir"].endswith(struct.pack("<HI", 0x0010, 0)), "VBA/dir missing terminator 0x0010"


def verify_macro_modules(path, expected_count):
    """Confirm oletools can extract the expected modules from the finished add-in."""
    from oletools.olevba import VBA_Parser

    parser = VBA_Parser(str(path))
    try:
        extracted = [(name, len(code)) for _, _, name, code in parser.extract_macros()]
    finally:
        parser.close()
    assert len(extracted) == expected_count, f"Expected {expected_count} extracted VBA modules, got {extracted}"
    return extracted
