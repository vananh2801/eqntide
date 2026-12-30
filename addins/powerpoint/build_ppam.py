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
_VBA_PROJECT_VERSION = 0x00B5  # Office 2016+ VBA7.1; empty cache forces PowerPoint to compile source

if not UI_ONLY:
    find_build_dependencies()

    from excel_press import CompressedVBA
    from filetime_compat import patch_filetime

    patch_filetime()

    from ms_ovba.vbaProject import VbaProject
    from ms_ovba.Models.Entities.std_module import StdModule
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
    #   Root Entry (0) -> child 7 (PROJECT)
    #     PROJECT (7, len=7, black): left 1 (VBA, len=3, red), right 6 (PROJECTwm, len=9, red)
    #   VBA (1) -> child 4 (_VBA_PROJECT)
    #     _VBA_PROJECT (4, len=12, black):
    #       left 5 (dir, len=3, black)
    #       right 3 (EqnTideEvents, len=13 'E', black): right 2 (EqnTideMacros, len=13 'M', red)
    entries = bytearray()
    entries += _cfb_dir_entry(
        "Root Entry",
        5,
        color=1,
        child=7,
        start=mini_start,
        size=mini_size,
    )
    entries += _cfb_dir_entry("VBA", 1, color=0, child=4, start=0, size=0)
    entries += _cfb_dir_entry(
        MODULE_NAME,
        2,
        color=0,
        start=info[mod_stream][0],
        size=info[mod_stream][1],
    )
    entries += _cfb_dir_entry(
        EVENTS_CLASS_NAME,
        2,
        color=1,
        right=2,
        start=info[events_stream][0],
        size=info[events_stream][1],
    )
    entries += _cfb_dir_entry(
        "_VBA_PROJECT",
        2,
        color=1,
        left=5,
        right=3,
        start=info["VBA/_VBA_PROJECT"][0],
        size=info["VBA/_VBA_PROJECT"][1],
    )
    entries += _cfb_dir_entry(
        "dir",
        2,
        color=1,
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
        right=6,
        start=info["PROJECT"][0],
        size=info["PROJECT"][1],
    )
    return entries


PPAM_PATH = ROOT / "addins/powerpoint/EqnTide.ppam"
BAS_PATH = ROOT / "addins/powerpoint/EqnTide.bas"
EVENTS_CLS_PATH = ROOT / "addins/powerpoint/EqnTideEvents.cls"
if UI_ONLY:
    with zipfile.ZipFile(PPAM_PATH, "r") as existing_ppam:
        vba_bytes = existing_ppam.read("ppt/vbaProject.bin")
    print(f"Reusing existing vbaProject.bin ({len(vba_bytes)} bytes)")
else:
    proj = VbaProject()
    proj.project_id = "{7B4E2D90-6C15-4F8A-9E31-51B7F2A08D19}"
    proj.include_projectwm()

    add_common_references(proj)

    mod = StdModule(MODULE_NAME)
    eqntide_src = read_vba_source(BAS_PATH)
    proj.add_module(mod)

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
        mod_stream_name: CompressedVBA(eqntide_src).compress(),
        events_stream_name: CompressedVBA(events_src).compress(),
        "VBA/_VBA_PROJECT": vba_project_hdr,
        "VBA/dir": CompressedVBA(raw_dir).compress(),
        "PROJECTwm": projectwm_bytes,
        "PROJECT": project_bytes,
    }
    vba_bytes = build_vba_ole2(streams, build_directory_tree, dir_sectors=2)
    print(f"Generated vbaProject.bin ({len(vba_bytes)} bytes)")

    compressed_sources = {
        "VBA/dir": raw_dir,
        mod_stream_name: eqntide_src,
        events_stream_name: events_src,
    }
    verify_vba_ole2(vba_bytes, streams, compressed_sources)

# 2. Prepare PresentationML OOXML components for .ppam
content_types_xml = """<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="bin" ContentType="application/vnd.ms-office.vbaProject"/>
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Default Extension="txt" ContentType="text/plain"/>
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
  <Relationship Id="rId3" Type="https://github.com/vananh2801/eqntide/relationships/license" Target="LICENSE.txt"/>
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
    write_customui(archive)
    archive.writestr("ppt/vbaProject.bin", vba_bytes)

if not UI_ONLY:
    extracted = verify_macro_modules(PPAM_PATH, expected_count=2)
    print(f"Successfully generated: {PPAM_PATH} ({PPAM_PATH.stat().st_size} bytes), modules={extracted}")
else:
    print(f"Successfully updated UI icons in: {PPAM_PATH} ({PPAM_PATH.stat().st_size} bytes)")
