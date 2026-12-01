import binascii
import io
import math
import os
from pathlib import Path
import struct
import sys
import uuid
import zipfile

ROOT = Path(__file__).resolve().parents[1]
WORD_TEMPLATE_DIR = ROOT / "word-template"
sys.path.insert(0, str(WORD_TEMPLATE_DIR))

try:
    import ms_ovba  # noqa: F401
    import olefile  # noqa: F401
    import oletools  # noqa: F401
except ImportError:
    for site_dir in sorted(Path.home().glob(".local/lib/python*/site-packages"), reverse=True):
        if (site_dir / "ms_ovba").is_dir() and str(site_dir) not in sys.path:
            sys.path.insert(0, str(site_dir))

UI_ONLY = "--ui-only" in sys.argv[1:]

PROJECT_NAME = "EqnTide"
MODULE_NAME = "EqnTideMacros"  # Must differ from PROJECT_NAME to avoid VBE namespace collision
_VBA_PROJECT_VERSION = 0x00B5  # Office 2016+ VBA7.1; empty cache forces PowerPoint to compile source

if not UI_ONLY:
    from excel_press import CompressedVBA
    from filetime_compat import patch_filetime

    patch_filetime()

    from ms_ovba.vbaProject import VbaProject
    from ms_ovba.Models.Entities.std_module import StdModule
    from ms_ovba.Models.Entities.reference import Reference
    from ms_ovba.Models.Entities.reference_registered import ReferenceRegistered
    from ms_ovba.Models.Fields.idSizeField import IdSizeField
    from ms_ovba.Models.Fields.doubleEncodedString import DoubleEncodedString
    from ms_ovba.Models.Fields.packed_data import PackedData
    from ms_ovba.Models.Fields.libid_reference import LibidReference
    from ms_ovba.Views.dirStream import DirStream
    from ms_ovba.Views.project import Project
    from ms_ovba.Views.projectWm import ProjectWm
    from ms_ovba_crypto import MsOvbaCrypto

    # Patch Project.__str__ to emit MS-OVBA compliant PROJECT stream.
    # References belong strictly in VBA/dir, NOT in the PROJECT stream.
    def patched_project_str(self):
        project = self._project
        project_id = project.project_id
        result = [f'ID="{project_id}"']
        for module in project.modules:
            result += [module.to_project_module_string()]
        result += ['HelpFile=""']
        result += [f'Name="{PROJECT_NAME}"']
        result += ['HelpContextID="' + str(project.help_context_id) + '"']
        result += ['VersionCompatible32="393222000"']
        for name, value in self.attributes.items():
            result += [f'{name}="{value}"']
        cmg = MsOvbaCrypto.encrypt(project_id, project.protection_state)
        dpb = MsOvbaCrypto.encrypt(project_id, project.password)
        gc = MsOvbaCrypto.encrypt(project_id, project.visibility_state)
        result += [f'CMG="{binascii.hexlify(cmg).upper().decode("ascii")}"']
        result += [f'DPB="{binascii.hexlify(dpb).upper().decode("ascii")}"']
        result += [f'GC="{binascii.hexlify(gc).upper().decode("ascii")}"']
        result += ['']
        result += ['[Host Extender Info]']
        result += [self.hostExtenderInfo]
        result += ['']
        result += ['[Workspace]']
        for module in project.modules:
            result += [f'{module.modName.value}=0, 0, 0, 0, C']
        result += ['']
        return "\r\n".join(result)

    Project.__str__ = patched_project_str

    # Patch DirStream to use PROJECT_NAME instead of hardcoded "VBAProject"
    def patched_dir_load_information(self):
        codepage = 0x04E4
        syskind = IdSizeField(1, 4, 3)  # 64-bit Windows
        compat_version = IdSizeField(74, 4, 3)
        lcid = IdSizeField(2, 4, 0x0409)
        lcid_invoke = IdSizeField(20, 4, 0x0409)
        codepage_record = IdSizeField(3, 2, codepage)
        project_name = IdSizeField(4, len(PROJECT_NAME), PROJECT_NAME)
        docstring = DoubleEncodedString([5, 0x0040], "")
        helpfile = DoubleEncodedString([6, 0x003D], "")
        help_context = IdSizeField(7, 4, self._project.help_context_id)
        lib_flags = IdSizeField(8, 4, 0)
        version = IdSizeField(9, 4, 0x65BE0257)
        minor_version = PackedData("H", 17)
        constants = DoubleEncodedString([12, 0x003C], "")

        information = [syskind]
        if self._include_compat:
            information.append(compat_version)
        information.extend([
            lcid,
            lcid_invoke,
            codepage_record,
            project_name,
            docstring,
            helpfile,
            help_context,
            lib_flags,
            version,
            minor_version,
            constants,
        ])
        return information

    DirStream._load_information = patched_dir_load_information


# ---------------------------------------------------------------------------
# Clean MS-CFB (OLE2) builder
# ---------------------------------------------------------------------------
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


def build_vba_ole2(streams: dict[str, bytes]) -> bytes:
    """Package PowerPoint VBA streams into a clean MS-CFB v3 container."""
    mod_stream = f"VBA/{MODULE_NAME}"
    stream_order = [
        mod_stream,
        "VBA/_VBA_PROJECT",
        "VBA/dir",
        "PROJECTwm",
        "PROJECT",
    ]
    small = [path for path in stream_order if len(streams[path]) < _MINI_CUTOFF]
    large = [path for path in stream_order if len(streams[path]) >= _MINI_CUTOFF]

    info: dict[str, tuple[int, int]] = {}

    mini_stream = bytearray()
    mini_fat = bytearray()
    for path in small:
        data = streams[path]
        start_mini = len(mini_stream) // _MINI_SECTOR_SIZE
        info[path] = (start_mini, len(data))
        mini_stream += data
        mini_stream += b"\x00" * ((-len(mini_stream)) % _MINI_SECTOR_SIZE)
        n_mini = max(1, math.ceil(len(data) / _MINI_SECTOR_SIZE))
        for idx in range(n_mini - 1):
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
    dir_sectors = 2

    fat_sectors = 1
    while True:
        total = fat_sectors + dir_sectors + mfat_sectors + ms_sectors + large_total
        if math.ceil(total / _FAT_PER_SECTOR) <= fat_sectors:
            break
        fat_sectors += 1

    dir_start = fat_sectors
    mfat_start = dir_start + dir_sectors
    ms_start = mfat_start + mfat_sectors
    cur = ms_start + ms_sectors
    for path in large:
        info[path] = (cur, len(streams[path]))
        cur += len(large_blobs[path]) // _SECTOR_SIZE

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
        start_s, _ = info[path]
        sector_count = len(large_blobs[path]) // _SECTOR_SIZE
        for idx in range(sector_count - 1):
            fat += struct.pack("<I", start_s + idx + 1)
        fat += struct.pack("<I", _ENDOFCHAIN)
    while len(fat) < fat_sectors * _SECTOR_SIZE:
        fat += struct.pack("<I", _FREESECT)

    # Directory RB-trees sorted by (len(name), name.upper()) per MS-CFB 2.6.4:
    #   Root Entry (0) -> child 6 (PROJECT)
    #     PROJECT (6, len=7, black): left 1 (VBA, len=3, red), right 5 (PROJECTwm, len=9, red)
    #   VBA (1) -> child 3 (_VBA_PROJECT)
    #     _VBA_PROJECT (3, len=12, black): left 4 (dir, len=3, red), right 2 (EqnTideMacros, len=13, red)
    entries = bytearray()
    entries += _cfb_dir_entry(
        "Root Entry",
        5,
        color=1,
        child=6,
        start=ms_start if ms_sectors > 0 else _ENDOFCHAIN,
        size=ms_logical,
    )
    entries += _cfb_dir_entry("VBA", 1, color=0, child=3, start=0, size=0)
    entries += _cfb_dir_entry(
        MODULE_NAME,
        2,
        color=0,
        start=info[mod_stream][0],
        size=info[mod_stream][1],
    )
    entries += _cfb_dir_entry(
        "_VBA_PROJECT",
        2,
        color=1,
        left=4,
        right=2,
        start=info["VBA/_VBA_PROJECT"][0],
        size=info["VBA/_VBA_PROJECT"][1],
    )
    entries += _cfb_dir_entry(
        "dir",
        2,
        color=0,
        start=info["VBA/dir"][0],
        size=info["VBA/dir"][1],
    )
    entries += _cfb_dir_entry(
        "PROJECTwm",
        2,
        color=0,
        start=info["PROJECTwm"][0],
        size=info["PROJECTwm"][1],
    )
    entries += _cfb_dir_entry(
        "PROJECT",
        2,
        color=1,
        left=1,
        right=5,
        start=info["PROJECT"][0],
        size=info["PROJECT"][1],
    )
    while len(entries) < dir_sectors * _SECTOR_SIZE:
        entries += _cfb_empty_entry()

    hdr = bytearray(512)
    hdr[0:8] = b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1"
    struct.pack_into("<H", hdr, 24, 0x003E)
    struct.pack_into("<H", hdr, 26, 0x0003)
    struct.pack_into("<H", hdr, 28, 0xFFFE)
    struct.pack_into("<H", hdr, 30, 9)
    struct.pack_into("<H", hdr, 32, 6)
    struct.pack_into("<I", hdr, 44, fat_sectors)
    struct.pack_into("<I", hdr, 48, dir_start)
    struct.pack_into("<I", hdr, 56, _MINI_CUTOFF)
    struct.pack_into("<I", hdr, 60, mfat_start)
    struct.pack_into("<I", hdr, 64, mfat_sectors)
    struct.pack_into("<I", hdr, 68, _ENDOFCHAIN)
    struct.pack_into("<I", hdr, 72, 0)
    for idx in range(min(fat_sectors, 109)):
        struct.pack_into("<I", hdr, 76 + idx * 4, idx)
    for idx in range(fat_sectors, 109):
        struct.pack_into("<I", hdr, 76 + idx * 4, _FREESECT)

    out = bytearray(hdr) + fat + entries + mini_fat + mini_stream
    for path in large:
        out += large_blobs[path]
    return bytes(out)


PPAM_PATH = ROOT / "powerpoint-template/EqnTide.ppam"
BAS_PATH = ROOT / "powerpoint-template/EqnTide.bas"
RIBBON_IMAGES = (
    ("iconInsertEq", "images/pencil-plus.png", ROOT / "assets/icons/generated/office-ribbon/pencil-plus-32.png"),
    ("iconEditEq", "images/edit.png", ROOT / "assets/icons/generated/office-ribbon/edit-32.png"),
    ("iconToggleLatex", "images/tex.png", ROOT / "assets/icons/generated/office-ribbon/tex-32.png"),
    ("iconBatchConv", "images/file-type-docx.png", ROOT / "assets/icons/generated/office-ribbon/file-type-docx-32.png"),
)

if UI_ONLY:
    with zipfile.ZipFile(PPAM_PATH, "r") as existing_ppam:
        vba_bytes = existing_ppam.read("ppt/vbaProject.bin")
    print(f"Reusing existing vbaProject.bin ({len(vba_bytes)} bytes)")
else:
    proj = VbaProject()
    proj.project_id = "{7B4E2D90-6C15-4F8A-9E31-51B7F2A08D19}"
    proj.include_projectwm()

    lib_stdole = LibidReference(
        uuid.UUID("{00020430-0000-0000-C000-000000000046}"),
        "2.0",
        "0",
        r"C:\Windows\System32\stdole2.tlb",
        "OLE Automation",
    )
    proj.add_reference(Reference(ReferenceRegistered(lib_stdole), "stdole"))

    lib_office = LibidReference(
        uuid.UUID("{2DF8D04C-5BFA-101B-BDE5-00AA0044DE52}"),
        "2.0",
        "0",
        r"C:\Program Files\Common Files\Microsoft Shared\OFFICE16\MSO.DLL",
        "Microsoft Office 16.0 Object Library",
    )
    proj.add_reference(Reference(ReferenceRegistered(lib_office), "Office"))

    mod = StdModule(MODULE_NAME)
    raw_bas = BAS_PATH.read_bytes()
    eqntide_src = raw_bas.replace(b"\r\n", b"\n").replace(b"\n", b"\r\n")
    try:
        eqntide_src.decode("ascii")
    except UnicodeDecodeError as exc:
        raise ValueError(f"{BAS_PATH} contains non-ASCII byte at offset {exc.start}") from exc
    proj.add_module(mod)

    raw_dir = DirStream(proj).to_bytes()
    project_bytes = str(Project(proj)).encode("ascii")
    projectwm_bytes = ProjectWm(proj).to_bytes()
    vba_project_hdr = struct.pack("<HHBH", 0x61CC, _VBA_PROJECT_VERSION, 0x00, 0x0000)

    mod_stream_name = f"VBA/{MODULE_NAME}"
    streams = {
        mod_stream_name: CompressedVBA(eqntide_src).compress(),
        "VBA/_VBA_PROJECT": vba_project_hdr,
        "VBA/dir": CompressedVBA(raw_dir).compress(),
        "PROJECTwm": projectwm_bytes,
        "PROJECT": project_bytes,
    }
    vba_bytes = build_vba_ole2(streams)
    print(f"Generated vbaProject.bin ({len(vba_bytes)} bytes)")

    import olefile
    from oletools.olevba import VBA_Parser, decompress_stream

    with olefile.OleFileIO(io.BytesIO(vba_bytes)) as ole:
        for required in ("PROJECT", "PROJECTwm", "VBA/_VBA_PROJECT", "VBA/dir", mod_stream_name):
            assert ole.exists(required), f"Missing {required} stream"
            ole.openstream(required).read()

        dir_dec = decompress_stream(ole.openstream("VBA/dir").read())
        assert dir_dec == raw_dir, f"VBA/dir roundtrip mismatch: {len(dir_dec)} != {len(raw_dir)}"
        assert dir_dec[-6:] == struct.pack("<HI", 0x0010, 0), "VBA/dir missing terminator 0x0010"
        assert decompress_stream(ole.openstream(mod_stream_name).read()) == eqntide_src

# 2. Prepare PresentationML OOXML components for .ppam
content_types_xml = """<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="bin" ContentType="application/vnd.ms-office.vbaProject"/>
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Default Extension="png" ContentType="image/png"/>
  <Override PartName="/ppt/presentation.xml" ContentType="application/vnd.ms-powerpoint.addin.macroEnabled.main+xml"/>
  <Override PartName="/ppt/slides/slide1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slide+xml"/>
  <Override PartName="/ppt/slideLayouts/slideLayout1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml"/>
  <Override PartName="/ppt/slideMasters/slideMaster1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml"/>
  <Override PartName="/ppt/theme/theme1.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/>
  <Override PartName="/ppt/presProps.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presProps+xml"/>
  <Override PartName="/ppt/viewProps.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.viewProps+xml"/>
  <Override PartName="/ppt/tableStyles.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.tableStyles+xml"/>
  <Override PartName="/customUI/customUI14.xml" ContentType="application/xml"/>
</Types>"""

root_rels = """<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="ppt/presentation.xml"/>
  <Relationship Id="rId2" Type="http://schemas.microsoft.com/office/2007/relationships/ui/extensibility" Target="customUI/customUI14.xml"/>
</Relationships>"""

presentation_rels = """<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="slideMasters/slideMaster1.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide1.xml"/>
  <Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/presProps" Target="presProps.xml"/>
  <Relationship Id="rId4" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/viewProps" Target="viewProps.xml"/>
  <Relationship Id="rId5" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="theme/theme1.xml"/>
  <Relationship Id="rId6" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/tableStyles" Target="tableStyles.xml"/>
  <Relationship Id="rId7" Type="http://schemas.microsoft.com/office/2006/relationships/vbaProject" Target="vbaProject.bin"/>
</Relationships>"""

slide_rels = """<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/>
</Relationships>"""

slide_layout_rels = """<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="../slideMasters/slideMaster1.xml"/>
</Relationships>"""

slide_master_rels = """<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="../theme/theme1.xml"/>
</Relationships>"""

presentation_xml = """<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:presentation xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"
                xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"
                xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
  <p:sldMasterIdLst>
    <p:sldMasterId id="2147483648" r:id="rId1"/>
  </p:sldMasterIdLst>
  <p:sldIdLst>
    <p:sldId id="256" r:id="rId2"/>
  </p:sldIdLst>
  <p:sldSz cx="12192000" cy="6858000"/>
  <p:notesSz cx="6858000" cy="9144000"/>
</p:presentation>"""

slide1_xml = """<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"
       xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"
       xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
  <p:cSld>
    <p:spTree>
      <p:nvGrpSpPr>
        <p:cNvPr id="1" name=""/>
        <p:cNvGrpSpPr/>
        <p:nvPr/>
      </p:nvGrpSpPr>
      <p:grpSpPr/>
    </p:spTree>
  </p:cSld>
  <p:clrMapOvr>
    <a:masterClrMapping/>
  </p:clrMapOvr>
</p:sld>"""

slide_layout1_xml = """<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sldLayout xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"
             xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"
             xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"
             type="blank"
             preserve="1">
  <p:cSld name="Blank">
    <p:spTree>
      <p:nvGrpSpPr>
        <p:cNvPr id="1" name=""/>
        <p:cNvGrpSpPr/>
        <p:nvPr/>
      </p:nvGrpSpPr>
      <p:grpSpPr/>
    </p:spTree>
  </p:cSld>
  <p:clrMapOvr>
    <a:masterClrMapping/>
  </p:clrMapOvr>
</p:sldLayout>"""

slide_master1_xml = """<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sldMaster xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"
             xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"
             xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
  <p:cSld>
    <p:spTree>
      <p:nvGrpSpPr>
        <p:cNvPr id="1" name=""/>
        <p:cNvGrpSpPr/>
        <p:nvPr/>
      </p:nvGrpSpPr>
      <p:grpSpPr/>
    </p:spTree>
  </p:cSld>
  <p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>
  <p:sldLayoutIdLst>
    <p:sldLayoutId id="2147483649" r:id="rId1"/>
  </p:sldLayoutIdLst>
</p:sldMaster>"""

theme1_xml = """<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="Office Theme">
  <a:themeElements>
    <a:clrScheme name="Office">
      <a:dk1><a:sysClr val="windowText" lastClr="000000"/></a:dk1>
      <a:lt1><a:sysClr val="window" lastClr="FFFFFF"/></a:lt1>
      <a:dk2><a:srgbClr val="44546A"/></a:dk2>
      <a:lt2><a:srgbClr val="E7E6E6"/></a:lt2>
      <a:accent1><a:srgbClr val="4472C4"/></a:accent1>
      <a:accent2><a:srgbClr val="ED7D31"/></a:accent2>
      <a:accent3><a:srgbClr val="A5A5A5"/></a:accent3>
      <a:accent4><a:srgbClr val="FFC000"/></a:accent4>
      <a:accent5><a:srgbClr val="5B9BD5"/></a:accent5>
      <a:accent6><a:srgbClr val="70AD47"/></a:accent6>
      <a:hlink><a:srgbClr val="0563C1"/></a:hlink>
      <a:folHlink><a:srgbClr val="954F72"/></a:folHlink>
    </a:clrScheme>
    <a:fontScheme name="Office">
      <a:majorFont><a:latin typeface="Calibri Light"/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont>
      <a:minorFont><a:latin typeface="Calibri"/><a:ea typeface=""/><a:cs typeface=""/></a:minorFont>
    </a:fontScheme>
    <a:fmtScheme name="Office">
      <a:fillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:fillStyleLst>
      <a:lnStyleLst><a:ln w="9525"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln></a:lnStyleLst>
      <a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst>
      <a:bgFillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:bgFillStyleLst>
    </a:fmtScheme>
  </a:themeElements>
</a:theme>"""

pres_props_xml = """<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:presentationPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"
                  xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"
                  xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"/>"""

view_props_xml = """<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:viewPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"
          xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"
          xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"/>"""

table_styles_xml = """<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<a:tblStyleLst xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" def="{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}"/>"""

rel_entries = "\n".join(
    f'  <Relationship Id="{rel_id}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="{target}"/>'
    for rel_id, target, _src in RIBBON_IMAGES
)
customui_rels = f"""<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
{rel_entries}
</Relationships>"""

customui14_xml = r"""<customUI xmlns="http://schemas.microsoft.com/office/2009/07/customui">
  <ribbon>
    <tabs>
      <tab id="EqnTideTab" label="EqnTide">
        <group id="EqnTideEqGroup" label="Equations">
          <button id="btnInsertEquation" label="Insert Equation" size="large" image="iconInsertEq" onAction="RibbonInsertEquation" screentip="Insert Equation" supertip="Opens EqnTide desktop to insert a new equation onto the slide." />
          <button id="btnEditEquation" label="Edit Equation" size="large" image="iconEditEq" onAction="RibbonEditEquation" screentip="Edit Equation" supertip="Opens the selected EqnTide picture or LaTeX in the editor. Native OMML editing is unavailable." />
          <button id="btnToggleLatex" label="Toggle LaTeX" size="large" image="iconToggleLatex" onAction="RibbonToggleLatex" screentip="Toggle LaTeX" supertip="Converts delimited $...$ or \[...\] text into slide equations, or selected equations back to LaTeX text." />
        </group>
        <group id="EqnTideToolsGroup" label="Tools">
          <button id="btnBatchConverter" label="Batch Converter" size="large" image="iconBatchConv" onAction="RibbonBatchConverter" screentip="Batch Converter" supertip="Launches the desktop batch document converter." />
        </group>
      </tab>
    </tabs>
  </ribbon>
</customUI>"""

# 3. Assemble .ppam ZIP
PPAM_PATH.parent.mkdir(parents=True, exist_ok=True)
with zipfile.ZipFile(PPAM_PATH, "w", zipfile.ZIP_DEFLATED) as archive:
    archive.writestr("[Content_Types].xml", content_types_xml)
    archive.writestr("_rels/.rels", root_rels)
    archive.writestr("ppt/_rels/presentation.xml.rels", presentation_rels)
    archive.writestr("ppt/slides/_rels/slide1.xml.rels", slide_rels)
    archive.writestr("ppt/slideLayouts/_rels/slideLayout1.xml.rels", slide_layout_rels)
    archive.writestr("ppt/slideMasters/_rels/slideMaster1.xml.rels", slide_master_rels)
    archive.writestr("ppt/presentation.xml", presentation_xml)
    archive.writestr("ppt/slides/slide1.xml", slide1_xml)
    archive.writestr("ppt/slideLayouts/slideLayout1.xml", slide_layout1_xml)
    archive.writestr("ppt/slideMasters/slideMaster1.xml", slide_master1_xml)
    archive.writestr("ppt/theme/theme1.xml", theme1_xml)
    archive.writestr("ppt/presProps.xml", pres_props_xml)
    archive.writestr("ppt/viewProps.xml", view_props_xml)
    archive.writestr("ppt/tableStyles.xml", table_styles_xml)
    archive.writestr("customUI/_rels/customUI14.xml.rels", customui_rels)
    archive.writestr("customUI/customUI14.xml", customui14_xml)
    for _rel_id, target, src_path in RIBBON_IMAGES:
        archive.writestr(f"customUI/{target}", src_path.read_bytes())
    archive.writestr("ppt/vbaProject.bin", vba_bytes)

if not UI_ONLY:
    vp = VBA_Parser(str(PPAM_PATH))
    extracted = [(name, len(code)) for (_, _, name, code) in vp.extract_macros()]
    vp.close()
    assert len(extracted) == 1, f"Expected 1 extracted VBA module, got {extracted}"
    print(f"Successfully generated: {PPAM_PATH} ({PPAM_PATH.stat().st_size} bytes), modules={extracted}")
else:
    print(f"Successfully updated UI icons in: {PPAM_PATH} ({PPAM_PATH.stat().st_size} bytes)")
