#!/usr/bin/env python3
"""Merge EqnTide registration without discarding other WPS add-ins."""
import argparse
import json
from pathlib import Path
import re
import xml.etree.ElementTree as ET


ADDINS = (
    ('wps', 'EqnTide', 'EqnTide_1.0.0/'),
    ('wpp', 'EqnTideSlides', 'EqnTideSlides_1.0.0/'),
)
MANAGED_NAMES = ('EqnTide', 'MathEditor', 'EqnTideSlides')


def _prune_empty_wps_dirs(base):
    for candidate in (base, base.parent, base.parent.parent):
        if candidate.name not in ('jsaddons', 'wps', 'wps_intl', 'Kingsoft'):
            break
        try:
            candidate.rmdir()
        except OSError:
            break


def _split_names(raw_names):
    return raw_names if isinstance(raw_names, list) else re.split(r'[,;\s]+', raw_names)


def _prune_auth_section(auth, section_key):
    section = auth.get(section_key)
    if not isinstance(section, dict):
        return []
    names = [name for name in _split_names(section.get('namelist', '')) if name and name not in MANAGED_NAMES]
    for name in MANAGED_NAMES:
        section.pop(name, None)
    remaining_keys = [key for key in section.keys() if key != 'namelist']
    if not names and not remaining_keys:
        auth.pop(section_key, None)
        return []
    section['namelist'] = ','.join(names)
    return names


def configure(base, uninstall=False):
    base = Path(base)
    publish = base / 'publish.xml'
    auth_path = base / 'authaddin.json'
    if uninstall:
        if publish.exists():
            root = ET.parse(publish).getroot()
            for node in list(root):
                if node.get('name') in MANAGED_NAMES:
                    root.remove(node)
            if len(root) == 0:
                publish.unlink()
            else:
                ET.ElementTree(root).write(publish, encoding='utf-8', xml_declaration=True)
        if auth_path.exists():
            auth = json.loads(auth_path.read_text(encoding='utf-8-sig'))
            for section_key, _, _ in ADDINS:
                _prune_auth_section(auth, section_key)
            if not auth:
                auth_path.unlink()
            else:
                auth_path.write_text(json.dumps(auth, ensure_ascii=False, indent=2), encoding='utf-8')
        _prune_empty_wps_dirs(base)
        return

    root = ET.parse(publish).getroot() if publish.exists() else ET.Element('jsplugins')
    auth = json.loads(auth_path.read_text(encoding='utf-8-sig')) if auth_path.exists() else {}
    for node in list(root):
        if node.get('name') in MANAGED_NAMES:
            root.remove(node)
    for section_key, name, url in ADDINS:
        ET.SubElement(root, 'jsplugin', name=name, type=section_key, version='1.0.0', enable='enable_dev', url=url)
        names = _prune_auth_section(auth, section_key)
        section = auth.setdefault(section_key, {})
        names.append(name)
        section[name] = dict(name=name, enable=True, isload=True, path=url, md5='', mode=2)
        section['namelist'] = ','.join(names)
    base.mkdir(parents=True, exist_ok=True)
    ET.ElementTree(root).write(publish, encoding='utf-8', xml_declaration=True)
    auth_path.write_text(json.dumps(auth, ensure_ascii=False, indent=2), encoding='utf-8')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path)
    parser.add_argument('--uninstall', action='store_true')
    args = parser.parse_args()
    configure(args.directory, args.uninstall)
