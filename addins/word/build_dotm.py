import io
import math
import os
import shutil
from pathlib import Path
import struct
import sys
import uuid
import zipfile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "addins/shared"))

MACOS = "--macos" in sys.argv[1:]
UI_ONLY = "--ui-only" in sys.argv[1:]

PROJECT_NAME = "EqnTide"
MODULE_NAME = "EqnTideMacros"  # Must differ from PROJECT_NAME to avoid VBE namespace collision
EVENTS_CLASS_NAME = "EqnTideEvents"
_VBA_PROJECT_VERSION = 0x00B5  # Office 2016+ VBA7.1; empty cache forces Word to compile source

if not UI_ONLY:
    try:
        import ms_ovba  # noqa: F401
        import olefile  # noqa: F401
        import oletools  # noqa: F401
    except ImportError:
        for site_dir in sorted(Path.home().glob(".local/lib/python*/site-packages"), reverse=True):
            if (site_dir / "ms_ovba").is_dir() and str(site_dir) not in sys.path:
                sys.path.insert(0, str(site_dir))

    from excel_press import CompressedVBA
    from filetime_compat import patch_filetime

    patch_filetime()

    from ms_ovba.vbaProject import VbaProject
    from ms_ovba.Models.Entities.std_module import StdModule
    from ms_ovba.Models.Entities.doc_module import DocModule
    from ms_ovba.Models.Entities.module_base import ModuleBase
    from ms_ovba.Models.Entities.reference import Reference
    from ms_ovba.Models.Entities.reference_registered import ReferenceRegistered
    from ms_ovba.Models.Fields.libid_reference import LibidReference
    from ms_ovba.Views.dirStream import DirStream
    from ms_ovba.Views.project import Project
    from ms_ovba.Views.projectWm import ProjectWm


    from project_views import configure_project_views
    from class_module import ClassModule

    configure_project_views(PROJECT_NAME)


# ---------------------------------------------------------------------------
# Clean MS-CFB (OLE2) builder without ms_cfb's 0x01/0x02 slack or color quirks
# ---------------------------------------------------------------------------
from cfb_entries import (
    _ENDOFCHAIN, _FREESECT, _FATSECT, _NOSTREAM, _SECTOR_SIZE,
    _MINI_SECTOR_SIZE, _MINI_CUTOFF, _FAT_PER_SECTOR,
    _cfb_dir_entry, _cfb_empty_entry,
)


def build_vba_ole2(streams: dict[str, bytes]) -> bytes:
    """Package VBA streams into a clean MS-CFB v3 container."""
    mod_stream = f"VBA/{MODULE_NAME}"
    events_stream = f"VBA/{EVENTS_CLASS_NAME}"
    stream_order = [
        "VBA/ThisDocument",
        mod_stream,
        events_stream,
        "VBA/_VBA_PROJECT",
        "VBA/dir",
        "PROJECTwm",
        "PROJECT",
    ]
    small = [p for p in stream_order if len(streams[p]) < _MINI_CUTOFF]
    large = [p for p in stream_order if len(streams[p]) >= _MINI_CUTOFF]

    info: dict[str, tuple[int, int]] = {}  # path -> (start_sector, size)

    # Mini stream (64-byte mini-sectors, padded to 512-byte sector boundary)
    mini_stream = bytearray()
    mini_fat = bytearray()
    for path in small:
        data = streams[path]
        start_mini = len(mini_stream) // _MINI_SECTOR_SIZE
        info[path] = (start_mini, len(data))
        mini_stream += data
        mini_stream += b"\x00" * ((-len(mini_stream)) % _MINI_SECTOR_SIZE)
        n_mini = max(1, math.ceil(len(data) / _MINI_SECTOR_SIZE))
        for i in range(n_mini - 1):
            mini_fat += struct.pack("<I", start_mini + i + 1)
        mini_fat += struct.pack("<I", _ENDOFCHAIN)

    ms_logical = len(mini_stream)
    mini_stream += b"\x00" * ((-len(mini_stream)) % _SECTOR_SIZE)
    ms_sectors = len(mini_stream) // _SECTOR_SIZE if mini_stream else 0
    mfat_sectors = max(1, math.ceil(len(mini_fat) / _SECTOR_SIZE))
    while len(mini_fat) < mfat_sectors * _SECTOR_SIZE:
        mini_fat += struct.pack("<I", _FREESECT)

    large_blobs = {
        p: streams[p] + b"\x00" * ((-len(streams[p])) % _SECTOR_SIZE)
        for p in large
    }
    large_total = sum(len(b) // _SECTOR_SIZE for b in large_blobs.values())
    dir_sectors = 3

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

    # Build FAT
    fat = bytearray()
    for _ in range(fat_sectors):
        fat += struct.pack("<I", _FATSECT)
    for i in range(dir_sectors - 1):
        fat += struct.pack("<I", dir_start + i + 1)
    fat += struct.pack("<I", _ENDOFCHAIN)
    for i in range(mfat_sectors - 1):
        fat += struct.pack("<I", mfat_start + i + 1)
    fat += struct.pack("<I", _ENDOFCHAIN)
    if ms_sectors > 0:
        for i in range(ms_sectors - 1):
            fat += struct.pack("<I", ms_start + i + 1)
        fat += struct.pack("<I", _ENDOFCHAIN)
    for path in large:
        start_s, _ = info[path]
        n = len(large_blobs[path]) // _SECTOR_SIZE
        for i in range(n - 1):
            fat += struct.pack("<I", start_s + i + 1)
        fat += struct.pack("<I", _ENDOFCHAIN)
    while len(fat) < fat_sectors * _SECTOR_SIZE:
        fat += struct.pack("<I", _FREESECT)

    # Directory RB-trees sorted by (len(name), name.upper()) per MS-CFB 2.6.4:
    #   Root Entry (0) -> child 8 (PROJECT)
    #     PROJECT (8, len=7, black): left 1 (VBA, len=3, red), right 7 (PROJECTwm, len=9, red)
    #   VBA (1) -> child 5 (_VBA_PROJECT)
    #     _VBA_PROJECT (5, len=12 '_', black):
    #       left 2 (ThisDocument, len=12 'T', black): left 6 (dir, len=3, red)
    #       right 4 (EqnTideEvents, len=13 'E', black): right 3 (EqnTideMacros, len=13 'M', red)
    entries = bytearray()
    entries += _cfb_dir_entry(
        "Root Entry", 5, color=1, child=8,
        start=ms_start if ms_sectors > 0 else _ENDOFCHAIN, size=ms_logical,
    )
    entries += _cfb_dir_entry("VBA", 1, color=0, child=5, start=0, size=0)
    entries += _cfb_dir_entry(
        "ThisDocument", 2, color=1, left=6,
        start=info["VBA/ThisDocument"][0], size=info["VBA/ThisDocument"][1],
    )
    entries += _cfb_dir_entry(
        MODULE_NAME, 2, color=0,
        start=info[mod_stream][0], size=info[mod_stream][1],
    )
    entries += _cfb_dir_entry(
        EVENTS_CLASS_NAME, 2, color=1, right=3,
        start=info[events_stream][0], size=info[events_stream][1],
    )
    entries += _cfb_dir_entry(
        "_VBA_PROJECT", 2, color=1, left=2, right=4,
        start=info["VBA/_VBA_PROJECT"][0], size=info["VBA/_VBA_PROJECT"][1],
    )
    entries += _cfb_dir_entry(
        "dir", 2, color=0,
        start=info["VBA/dir"][0], size=info["VBA/dir"][1],
    )
    entries += _cfb_dir_entry(
        "PROJECTwm", 2, color=0,
        start=info["PROJECTwm"][0], size=info["PROJECTwm"][1],
    )
    entries += _cfb_dir_entry(
        "PROJECT", 2, color=1, left=1, right=7,
        start=info["PROJECT"][0], size=info["PROJECT"][1],
    )
    while len(entries) < dir_sectors * _SECTOR_SIZE:
        entries += _cfb_empty_entry()

    # Header (512 bytes)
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
    for i in range(min(fat_sectors, 109)):
        struct.pack_into("<I", hdr, 76 + i * 4, i)
    for i in range(fat_sectors, 109):
        struct.pack_into("<I", hdr, 76 + i * 4, _FREESECT)

    out = bytearray(hdr) + fat + entries + mini_fat + mini_stream
    for path in large:
        out += large_blobs[path]
    return bytes(out)


DOTM_PATH = ROOT / "addins/word/EqnTide.dotm"
BAS_PATH = ROOT / "addins/word/EqnTide.bas"
EVENTS_CLS_PATH = ROOT / "addins/word/EqnTideEvents.cls"
if MACOS:
    DOTM_PATH = ROOT / "addins/macos/EqnTide.dotm"
    BAS_PATH = ROOT / "addins/macos/Word.bas"

RIBBON_IMAGES = (
    ("iconInsertEq", "images/pencil-plus.png", ROOT / "assets/icons/generated/office-ribbon/pencil-plus-32.png"),
    ("iconEditEq", "images/edit.png", ROOT / "assets/icons/generated/office-ribbon/edit-32.png"),
    ("iconToggleLatex", "images/tex.png", ROOT / "assets/icons/generated/office-ribbon/tex-32.png"),
    ("iconBatchConv", "images/file-type-docx.png", ROOT / "assets/icons/generated/office-ribbon/file-type-docx-32.png"),
)

if UI_ONLY:
    with zipfile.ZipFile(DOTM_PATH, "r") as existing_dotm:
        vba_bytes = existing_dotm.read("word/vbaProject.bin")
    print(f"Reusing existing vbaProject.bin ({len(vba_bytes)} bytes)")
else:
    # 1. Build VBA project metadata & streams
    proj = VbaProject()
    proj.project_id = "{29F9E300-746A-4D92-BF39-382903C5D610}"
    proj.include_projectwm()

    # External TypeLib references (matches MathType Commands 2016.dotm: stdole 2.0 + Office 2.0)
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

    # ThisDocument document module (must match Word Document coclass attributes)
    this_doc = DocModule("ThisDocument")
    this_doc_src = (
        b'Attribute VB_Name = "ThisDocument"\r\n'
        b'Attribute VB_Base = "0{00020906-0000-0000-C000-000000000046}"\r\n'
        b"Attribute VB_GlobalNameSpace = False\r\n"
        b"Attribute VB_Creatable = False\r\n"
        b"Attribute VB_PredeclaredId = True\r\n"
        b"Attribute VB_Exposed = True\r\n"
        b"Attribute VB_TemplateDerived = False\r\n"
        b"Attribute VB_Customizable = True\r\n"
    )
    proj.add_module(this_doc)

    # EqnTideMacros standard code module (CRLF line endings required by MS-OVBA)
    mod = StdModule(MODULE_NAME)
    with open(BAS_PATH, "rb") as bf:
        raw_bas = bf.read()
    if MACOS:
        raw_bas = (BAS_PATH.parent / "Common.bas").read_bytes() + raw_bas
    eqntide_src = raw_bas.replace(b"\r\n", b"\n").replace(b"\n", b"\r\n")
    try:
        eqntide_src.decode("ascii")
    except UnicodeDecodeError as exc:
        raise ValueError(f"{BAS_PATH} contains non-ASCII byte at offset {exc.start}") from exc
    proj.add_module(mod)

    # EqnTideEvents class module (WithEvents Application double-click sink)
    events_mod = ClassModule(EVENTS_CLASS_NAME)
    with open(EVENTS_CLS_PATH, "rb") as cf:
        raw_cls = cf.read()
    events_src = raw_cls.replace(b"\r\n", b"\n").replace(b"\n", b"\r\n")
    try:
        events_src.decode("ascii")
    except UnicodeDecodeError as exc:
        raise ValueError(f"{EVENTS_CLS_PATH} contains non-ASCII byte at offset {exc.start}") from exc
    proj.add_module(events_mod)

    raw_dir = DirStream(proj).to_bytes()
    project_bytes = str(Project(proj)).encode("ascii")
    projectwm_bytes = ProjectWm(proj).to_bytes()
    vba_project_hdr = struct.pack("<HHBH", 0x61CC, _VBA_PROJECT_VERSION, 0x00, 0x0000)

    mod_stream_name = f"VBA/{MODULE_NAME}"
    events_stream_name = f"VBA/{EVENTS_CLASS_NAME}"
    streams = {
        "VBA/ThisDocument": CompressedVBA(this_doc_src).compress(),
        mod_stream_name: CompressedVBA(eqntide_src).compress(),
        events_stream_name: CompressedVBA(events_src).compress(),
        "VBA/_VBA_PROJECT": vba_project_hdr,
        "VBA/dir": CompressedVBA(raw_dir).compress(),
        "PROJECTwm": projectwm_bytes,
        "PROJECT": project_bytes,
    }
    vba_bytes = build_vba_ole2(streams)
    print(f"Generated vbaProject.bin ({len(vba_bytes)} bytes)")

    # Verify MS-OVBA & MS-CFB integrity before packaging
    import olefile
    from oletools.olevba import VBA_Parser, decompress_stream

    ole = olefile.OleFileIO(io.BytesIO(vba_bytes))
    for required in (
        "PROJECT",
        "PROJECTwm",
        "VBA/_VBA_PROJECT",
        "VBA/dir",
        "VBA/ThisDocument",
        mod_stream_name,
        events_stream_name,
    ):
        assert ole.exists(required), f"Missing {required} stream"
        ole.openstream(required).read()

    dir_dec = decompress_stream(ole.openstream("VBA/dir").read())
    assert dir_dec == raw_dir, f"VBA/dir roundtrip mismatch: {len(dir_dec)} != {len(raw_dir)}"
    assert dir_dec[-6:] == struct.pack("<HI", 0x0010, 0), "VBA/dir missing terminator 0x0010"
    assert decompress_stream(ole.openstream("VBA/ThisDocument").read()) == this_doc_src
    assert decompress_stream(ole.openstream(mod_stream_name).read()) == eqntide_src
    assert decompress_stream(ole.openstream(events_stream_name).read()) == events_src
    ole.close()

# 2. Prepare OOXML components for .dotm
content_types_xml = """<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="bin" ContentType="application/vnd.ms-office.vbaProject"/>
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Default Extension="png" ContentType="image/png"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.ms-word.template.macroEnabledTemplate.main+xml"/>
  <Override PartName="/word/vbaData.xml" ContentType="application/vnd.ms-word.vbaData+xml"/>
  <Override PartName="/word/settings.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml"/>
  <Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>
  <Override PartName="/customUI/customUI14.xml" ContentType="application/xml"/>
</Types>"""

root_rels = """<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
  <Relationship Id="rId2" Type="http://schemas.microsoft.com/office/2007/relationships/ui/extensibility" Target="customUI/customUI14.xml"/>
</Relationships>"""

doc_rels = """<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings" Target="settings.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
  <Relationship Id="rId3" Type="http://schemas.microsoft.com/office/2006/relationships/vbaProject" Target="vbaProject.bin"/>
</Relationships>"""

vba_rels = """<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.microsoft.com/office/2006/relationships/wordVbaData" Target="vbaData.xml"/>
</Relationships>"""

p_up = PROJECT_NAME.upper()
m_up = MODULE_NAME.upper()
vba_data_xml = f"""<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<wne:vbaSuppData xmlns:wne="http://schemas.microsoft.com/office/word/2006/wordml">
  <wne:mcds>
    <wne:mcd wne:macroName="{p_up}.{m_up}.AUTOEXEC" wne:name="{PROJECT_NAME}.{MODULE_NAME}.AutoExec" wne:bEncrypt="00" wne:cmg="56"/>
    <wne:mcd wne:macroName="{p_up}.{m_up}.INSERTEQUATIONMACRO" wne:name="{PROJECT_NAME}.{MODULE_NAME}.InsertEquationMacro" wne:bEncrypt="00" wne:cmg="56"/>
    <wne:mcd wne:macroName="{p_up}.{m_up}.EDITEQUATIONMACRO" wne:name="{PROJECT_NAME}.{MODULE_NAME}.EditEquationMacro" wne:bEncrypt="00" wne:cmg="56"/>
    <wne:mcd wne:macroName="{p_up}.{m_up}.TOGGLELATEXMACRO" wne:name="{PROJECT_NAME}.{MODULE_NAME}.ToggleLatexMacro" wne:bEncrypt="00" wne:cmg="56"/>
    <wne:mcd wne:macroName="{p_up}.{m_up}.BATCHCONVERTERMACRO" wne:name="{PROJECT_NAME}.{MODULE_NAME}.BatchConverterMacro" wne:bEncrypt="00" wne:cmg="56"/>
  </wne:mcds>
</wne:vbaSuppData>"""

rel_entries = "\n".join(
    f'  <Relationship Id="{rel_id}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="{target}"/>'
    for rel_id, target, _src in RIBBON_IMAGES
)
customui_rels = f"""<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
{rel_entries}
</Relationships>"""

document_xml = """<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:body>
    <w:p/>
  </w:body>
</w:document>"""

settings_xml = """<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"/>"""

styles_xml = """<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"/>"""

customui14_xml = r"""<customUI xmlns="http://schemas.microsoft.com/office/2009/07/customui" onLoad="RibbonOnLoad">
  <ribbon>
    <tabs>
      <tab id="EqnTideTab" label="EqnTide">
        <group id="EqnTideEqGroup" label="Equations">
          <button id="btnInsertEquation" label="Insert Equation" size="large" image="iconInsertEq" onAction="RibbonInsertEquation" screentip="Insert Equation" supertip="Opens EqnTide desktop to insert a new equation at the current cursor position." />
          <button id="btnEditEquation" label="Edit Equation" size="large" image="iconEditEq" onAction="RibbonEditEquation" screentip="Edit Equation" supertip="Opens the selected equation (OMML or MathType) in EqnTide desktop." />
          <button id="btnToggleLatex" label="Toggle LaTeX" size="large" image="iconToggleLatex" onAction="RibbonToggleLatex" screentip="Toggle LaTeX" supertip="Converts selected $...$ or \[...\] text into a native equation, or selected equation into LaTeX text." />
        </group>
        <group id="EqnTideToolsGroup" label="Tools">
          <button id="btnBatchConverter" label="Batch Converter" size="large" image="iconBatchConv" onAction="RibbonBatchConverter" screentip="Batch Converter" supertip="Launches the desktop batch document converter for bulk .docx processing." />
        </group>
      </tab>
    </tabs>
  </ribbon>
</customUI>"""

# 3. Assemble .dotm ZIP
with zipfile.ZipFile(DOTM_PATH, "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr("[Content_Types].xml", content_types_xml)
    z.writestr("_rels/.rels", root_rels)
    z.writestr("word/_rels/document.xml.rels", doc_rels)
    z.writestr("word/_rels/vbaProject.bin.rels", vba_rels)
    z.writestr("word/document.xml", document_xml)
    z.writestr("word/settings.xml", settings_xml)
    z.writestr("word/styles.xml", styles_xml)
    z.writestr("word/vbaData.xml", vba_data_xml)
    z.writestr("customUI/_rels/customUI14.xml.rels", customui_rels)
    z.writestr("customUI/customUI14.xml", customui14_xml)
    for _rel_id, target, src_path in RIBBON_IMAGES:
        with open(src_path, "rb") as img_file:
            z.writestr(f"customUI/{target}", img_file.read())
    z.writestr("word/vbaProject.bin", vba_bytes)

if not UI_ONLY:
    # Verify full .dotm via oletools VBA_Parser
    vp = VBA_Parser(str(DOTM_PATH))
    extracted = [(name, len(code)) for (_, _, name, code) in vp.extract_macros()]
    vp.close()
    assert len(extracted) == 3, f"Expected 3 extracted VBA modules, got {extracted}"
    print(f"Successfully generated: {DOTM_PATH} ({os.path.getsize(DOTM_PATH)} bytes), modules={extracted}")
else:
    print(f"Successfully updated UI icons in: {DOTM_PATH} ({os.path.getsize(DOTM_PATH)} bytes)")
