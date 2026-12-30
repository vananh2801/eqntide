from pathlib import Path
import struct
import sys
import zipfile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "addins/shared"))

from cfb_entries import _cfb_dir_entry
from customui import write_customui
from vba_ole2 import build_vba_ole2
from vba_project import (
    add_common_references, find_build_dependencies, read_vba_source,
    verify_macro_modules, verify_vba_ole2,
)

UI_ONLY = "--ui-only" in sys.argv[1:]

PROJECT_NAME = "EqnTide"
MODULE_NAME = "EqnTideMacros"  # Must differ from PROJECT_NAME to avoid VBE namespace collision
EVENTS_CLASS_NAME = "EqnTideEvents"
_VBA_PROJECT_VERSION = 0x00B5  # Office 2016+ VBA7.1; empty cache forces Word to compile source

if not UI_ONLY:
    find_build_dependencies()

    from excel_press import CompressedVBA
    from filetime_compat import patch_filetime

    patch_filetime()

    from ms_ovba.vbaProject import VbaProject
    from ms_ovba.Models.Entities.std_module import StdModule
    from ms_ovba.Models.Entities.doc_module import DocModule
    from ms_ovba.Views.dirStream import DirStream
    from ms_ovba.Views.project import Project
    from ms_ovba.Views.projectWm import ProjectWm

    from project_views import configure_project_views
    from class_module import ClassModule

    configure_project_views(PROJECT_NAME)


def build_directory_tree(info, mini_start, mini_size):
    """Lay out the host-specific directory entries and red-black trees."""
    mod_stream = f"VBA/{MODULE_NAME}"
    events_stream = f"VBA/{EVENTS_CLASS_NAME}"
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
        start=mini_start, size=mini_size,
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
    return entries


DOTM_PATH = ROOT / "addins/word/EqnTide.dotm"
BAS_PATH = ROOT / "addins/word/EqnTide.bas"
EVENTS_CLS_PATH = ROOT / "addins/word/EqnTideEvents.cls"
if UI_ONLY:
    with zipfile.ZipFile(DOTM_PATH, "r") as existing_dotm:
        vba_bytes = existing_dotm.read("word/vbaProject.bin")
    print(f"Reusing existing vbaProject.bin ({len(vba_bytes)} bytes)")
else:
    # 1. Build VBA project metadata & streams
    proj = VbaProject()
    proj.project_id = "{29F9E300-746A-4D92-BF39-382903C5D610}"
    proj.include_projectwm()

    add_common_references(proj)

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
    eqntide_src = read_vba_source(BAS_PATH)
    proj.add_module(mod)

    # EqnTideEvents class module (WithEvents Application double-click sink)
    events_mod = ClassModule(EVENTS_CLASS_NAME)
    events_src = read_vba_source(EVENTS_CLS_PATH)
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
    vba_bytes = build_vba_ole2(streams, build_directory_tree, dir_sectors=3)
    print(f"Generated vbaProject.bin ({len(vba_bytes)} bytes)")

    compressed_sources = {
        "VBA/dir": raw_dir,
        "VBA/ThisDocument": this_doc_src,
        mod_stream_name: eqntide_src,
        events_stream_name: events_src,
    }
    verify_vba_ole2(vba_bytes, streams, compressed_sources)

# 2. Prepare OOXML components for .dotm
content_types_xml = """<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="bin" ContentType="application/vnd.ms-office.vbaProject"/>
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Default Extension="txt" ContentType="text/plain"/>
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
  <Relationship Id="rId3" Type="https://github.com/vananh2801/eqntide/relationships/license" Target="LICENSE.txt"/>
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
    <wne:mcd wne:macroName="{p_up}.{m_up}.INSERTTIKZMACRO" wne:name="{PROJECT_NAME}.{MODULE_NAME}.InsertTikzMacro" wne:bEncrypt="00" wne:cmg="56"/>
    <wne:mcd wne:macroName="{p_up}.{m_up}.EDITTIKZMACRO" wne:name="{PROJECT_NAME}.{MODULE_NAME}.EditTikzMacro" wne:bEncrypt="00" wne:cmg="56"/>
    <wne:mcd wne:macroName="{p_up}.{m_up}.TOGGLETIKZMACRO" wne:name="{PROJECT_NAME}.{MODULE_NAME}.ToggleTikzMacro" wne:bEncrypt="00" wne:cmg="56"/>
    <wne:mcd wne:macroName="{p_up}.{m_up}.BATCHCONVERTERMACRO" wne:name="{PROJECT_NAME}.{MODULE_NAME}.BatchConverterMacro" wne:bEncrypt="00" wne:cmg="56"/>
  </wne:mcds>
</wne:vbaSuppData>"""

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
    write_customui(z)
    z.writestr("word/vbaProject.bin", vba_bytes)

if not UI_ONLY:
    extracted = verify_macro_modules(DOTM_PATH, expected_count=3)
    print(f"Successfully generated: {DOTM_PATH} ({DOTM_PATH.stat().st_size} bytes), modules={extracted}")
else:
    print(f"Successfully updated UI icons in: {DOTM_PATH} ({DOTM_PATH.stat().st_size} bytes)")
