"""Write the shared Office Ribbon and image parts to an OOXML archive."""

from pathlib import Path

ICON_DIR = Path(__file__).resolve().parents[2] / "assets/icons/generated/office-ribbon"
RIBBON_IMAGES = (
    ("iconInsertEq", "images/pencil-plus.png", ICON_DIR / "pencil-plus-32.png"),
    ("iconEditEq", "images/edit.png", ICON_DIR / "edit-32.png"),
    ("iconToggleLatex", "images/tex.png", ICON_DIR / "tex-32.png"),
    ("iconInsertTikz", "images/photo-plus.png", ICON_DIR / "photo-plus-32.png"),
    ("iconEditTikz", "images/photo-edit.png", ICON_DIR / "photo-edit-32.png"),
    ("iconToggleTikz", "images/photo-code.png", ICON_DIR / "photo-code-32.png"),
    ("iconBatchConv", "images/file-type-docx.png", ICON_DIR / "file-type-docx-32.png"),
)

rel_entries = "\n".join(
    f'  <Relationship Id="{rel_id}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="{target}"/>'
    for rel_id, target, _src in RIBBON_IMAGES
)
customui_rels = f"""<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
{rel_entries}
</Relationships>"""

customui14_xml = r"""<customUI xmlns="http://schemas.microsoft.com/office/2009/07/customui" onLoad="RibbonOnLoad">
  <ribbon>
    <tabs>
      <tab id="EqnTideTab" label="EqnTide">
        <group id="EqnTideEqGroup" getLabel="RibbonGetLabel">
          <button id="btnInsertEquation" getLabel="RibbonGetLabel" size="large" image="iconInsertEq" onAction="RibbonInsertEquation" getScreentip="RibbonGetScreentip" getSupertip="RibbonGetSupertip" />
          <button id="btnEditEquation" getLabel="RibbonGetLabel" size="large" image="iconEditEq" onAction="RibbonEditEquation" getScreentip="RibbonGetScreentip" getSupertip="RibbonGetSupertip" />
          <button id="btnToggleLatex" getLabel="RibbonGetLabel" size="large" image="iconToggleLatex" onAction="RibbonToggleLatex" getScreentip="RibbonGetScreentip" getSupertip="RibbonGetSupertip" />
        </group>
        <group id="EqnTideTikzGroup" getLabel="RibbonGetLabel">
          <button id="btnInsertTikz" getLabel="RibbonGetLabel" size="large" image="iconInsertTikz" onAction="RibbonInsertTikz" getScreentip="RibbonGetScreentip" getSupertip="RibbonGetSupertip" />
          <button id="btnEditTikz" getLabel="RibbonGetLabel" size="large" image="iconEditTikz" onAction="RibbonEditTikz" getScreentip="RibbonGetScreentip" getSupertip="RibbonGetSupertip" />
          <button id="btnToggleTikz" getLabel="RibbonGetLabel" size="large" image="iconToggleTikz" onAction="RibbonToggleTikz" getScreentip="RibbonGetScreentip" getSupertip="RibbonGetSupertip" />
        </group>
        <group id="EqnTideToolsGroup" getLabel="RibbonGetLabel">
          <button id="btnBatchConverter" getLabel="RibbonGetLabel" size="large" image="iconBatchConv" onAction="RibbonBatchConverter" getScreentip="RibbonGetScreentip" getSupertip="RibbonGetSupertip" />
        </group>
      </tab>
    </tabs>
  </ribbon>
</customUI>"""


def write_customui(archive):
    """Embed the Ribbon, image relationships, and PNG assets."""
    root = Path(__file__).resolve().parents[2]
    archive.writestr("LICENSE.txt", (root / "addins/LICENSE").read_bytes() + b"\nTabler Icons\n" +
                     (root / "assets/icons/sources/tabler/LICENSE.txt").read_bytes())
    archive.writestr("customUI/_rels/customUI14.xml.rels", customui_rels)
    archive.writestr("customUI/customUI14.xml", customui14_xml)
    for _, target, source in RIBBON_IMAGES:
        archive.writestr(f"customUI/{target}", source.read_bytes())
