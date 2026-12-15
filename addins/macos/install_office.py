"""Install the Mac-specific Office templates and their AppleScriptTask helpers."""
import argparse
import os
from pathlib import Path
import shlex
import tempfile

HOSTS = {
    "word": ("Word", "com.microsoft.Word", "dotm"),
    "powerpoint": ("PowerPoint", "com.microsoft.Powerpoint", "ppam"),
}


def replace_file(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as stream:
        staged = Path(stream.name)
        try:
            stream.write(data)
            stream.close()
            os.replace(staged, path)
        finally:
            staged.unlink(missing_ok=True)


def configure(home, source, action):
    library = home / "Library"
    office = library / "Group Containers/UBF8T346G9.Office"
    content = next((office / name for name in ("User Content.localized", "User Content")
                    if (office / name).is_dir()), office / "User Content.localized")
    startup = next((content / name for name in ("Startup.localized", "Startup")
                    if (content / name).is_dir()), content / "Startup.localized")
    for host, (folder, bundle_id, extension) in HOSTS.items():
        template = startup / folder / f"EqnTide.{extension}"
        scripts = library / "Application Scripts" / bundle_id
        script = scripts / "EqnTide.applescript"
        helper = scripts / "EqnTideBridge.py"
        launcher = scripts / "EqnTidePython.sh"
        if action == "uninstall":
            for path in (template, script, helper, launcher):
                path.unlink(missing_ok=True)
            continue
        if action == "refresh" and not (template.is_file() and script.is_file()):
            continue
        templates = source.parent / f"{host}-template" if source.name == "scripts" else source
        payload = (templates / template.name).read_bytes()
        bridge = (source / "office_bridge.py").read_bytes()
        apple = (source / "EqnTide.applescript").read_text(encoding="utf-8")
        # Only installer-controlled paths enter the shell command. Requests travel in a file.
        tools = source if source.name == "scripts" else source.parents[1] / "scripts/install"
        command = shlex.join(["/bin/sh", str(launcher), str(helper), host])
        escaped = command.replace("\\", "\\\\").replace('"', '\\"')
        replace_file(launcher, (tools / "macos-python.sh").read_bytes())
        replace_file(helper, bridge)
        replace_file(script, apple.replace("@COMMAND@", escaped).encode())
        replace_file(template, payload)
        print(f"Installed {template}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("action", choices=("install", "refresh", "uninstall"))
    args = parser.parse_args()
    configure(Path.home(), Path(__file__).resolve().parent, args.action)
