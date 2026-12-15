# EqnTide

A standalone, high-performance **bidirectional math equation converter and editor** for `.docx` documents between **OMML** (Word's native Office Math Markup Language), **MathType** (`Equation.DSMT4` / `Equation.3` OLE objects with EMF/WMF/PNG previews), and **LaTeX** — without requiring Microsoft Word, MathType, or Windows for conversion.

![EqnTide Desktop Equation Editor in Ayu Light and Ayu Dark themes](docs/screenshots/yarutheme.png)

---

## Features

- **To Modern MathType**: Converts mixed OMML, legacy `Equation.3` / `Equation.2` OLE and WMF/EMF equations, and existing MathType in one pass into modern `Equation.DSMT4` OLE objects with vector EMF (or PNG) previews using bundled STIX Two Math fonts. Existing MathType is re-typeset by default.
- **To OMML**: Converts modern MathType and legacy OLE/WMF/EMF equations into native Word `<m:oMath>` in one pass, preserving existing OMML.
- **Full Package & Batch Processing**: Converts `document.xml`, headers, footers, footnotes, and endnotes across single `.docx` files or entire folder trees recursively.
- **Desktop Editor & Office Add-ins**: Lightweight visual structural equation editor with live LaTeX sync, integrated with Microsoft Word, Microsoft PowerPoint, and WPS Office (Writer and Presentation) via a local offline bridge.

---

## Installation & Office Integration

> **Platform scope:** Official releases target **Windows (x64)**, **Linux (x64)**, and **macOS (Apple Silicon `arm64` & Intel `x64`)**. Word and PowerPoint use platform-specific VBA add-ins (`.dotm` / `.ppam`) on Windows and macOS (experimental). WPS Office uses JS add-ins for Writer (`wps`) and Presentation (`wpp`). All add-ins talk to the local bridge on `http://127.0.0.1:17890` — everything stays offline with no telemetry (only **About → Check for updates** queries GitHub Releases on demand).

### Windows

Download and run **`eqntide-<version>-windows-x64-setup.exe`** from [GitHub Releases](https://github.com/vananh2801/eqntide/releases/latest) (prompts for Administrator UAC). It installs EqnTide under `C:\Program Files\EqnTide` and automatically configures Word, PowerPoint, and WPS add-ins plus the per-user local bridge for every Windows account. Close Word, PowerPoint, and WPS before upgrading.

### Linux

- **DEB / RPM (recommended):** Automatically installs binaries under `/usr/bin` & `/usr/lib/eqntide`, registers WPS Writer & Presentation add-ins, and configures the per-user `eqntide.service`:
  ```bash
  # Debian / Ubuntu / Mint / LMDE
  sudo apt-get install ./eqntide-<version>-linux-x64.deb

  # Fedora / RHEL / openSUSE
  sudo dnf install ./eqntide-<version>-linux-x64.rpm
  ```
- **Portable (`eqntide-<version>-linux-x64.tar.gz`):** Extract to a stable folder and run:
  ```bash
  ./install-user.sh                       # Register eqntide:// desktop entry
  bash scripts/install-addin.sh           # Register WPS Writer & Presentation add-ins (--uninstall to remove)
  bash scripts/install-bridge-service.sh  # Optional systemd user bridge (--print-unit to preview)
  ```

### macOS

- **App bundle (`eqntide-<version>-macos-arm64.tar.gz` / `eqntide-<version>-macos-x64.tar.gz`):** Extract the archive and move `EqnTide.app` from the versioned folder to `/Applications` or `~/Applications`.

#### Optional Office integrations

Close Office and WPS before installing or removing add-ins. Use Python 3.9+ from a persistent installation. Adjust the app path for a per-user install under `~/Applications`.

```bash
scripts="/Applications/EqnTide.app/Contents/MacOS/scripts"
bash "$scripts/install-bridge-service.sh"
bash "$scripts/install-addin.sh" --all
```

Use `--office` for Word and PowerPoint only, `--wps` for WPS Writer and Presentation only (the default), or `--all` for both suites. The login bridge is optional if EqnTide is already running. Restart the Office apps and check the **EqnTide** tab. Updates refresh previously installed add-ins only.

**Microsoft Office for Mac is experimental.** The installer uses the default Office startup folders under `~/Library/Group Containers/UBF8T346G9.Office/User Content.localized/Startup.localized/` and installs an AppleScriptTask handler and Python helper under each host's `~/Library/Application Scripts/` directory. If the tab is missing, check the configured Word Startup folder or load `PowerPoint/EqnTide.ppam` through **Tools → PowerPoint Add-ins**. Follow your organization's macro policy. Reinstall if the Python interpreter moves.

- **Word** supports insertion at the cursor and editing or toggling one equation in an editable main document with Track Changes off. Select one delimited LaTeX expression to convert it to native math.
- **PowerPoint** inserts an editable PNG at slide center. Select the entire EqnTide picture to edit it or toggle it to LaTeX. To convert back, select a standalone text box containing one delimited expression. Grouped, rotated, linked, and animated objects are outside this workflow.
- **Verification** should use a disposable document and slide. Insert and edit a fraction, cancel an edit, toggle it to LaTeX and back, then reopen the saved file and edit again. Office host behavior needs verification on a real Mac.

To uninstall, keep the same suite flag used for installation. Remove the login service separately if it is no longer needed.

```bash
bash "$scripts/install-addin.sh" --all --uninstall
bash "$scripts/install-bridge-service.sh" --uninstall
```

### Troubleshooting

- **Bridge health:** Open or curl `http://127.0.0.1:17890/health` (expects `"status":"ok"`).
- **Error reports:** Failed conversions save redacted diagnostic bundles under **About → Error Reports** (`--error-report-dir` in CLI).
- **Logs:** `journalctl --user -u eqntide.service -n 50 --no-pager` (Linux) or `%LOCALAPPDATA%\EqnTide\logs` (Windows).

<details>
<summary>Advanced installation details, silent flags &amp; manual add-in sideloading</summary>

- **Windows silent / enterprise install:** Supports `/S` for silent installs and `/S /RESTART` to relaunch `eqntide-desktop.exe` non-elevated. Machine-wide registration lives under 64-bit `HKLM` with a per-user login hook (`HKLM\Software\Microsoft\Windows\CurrentVersion\Run\EqnTideSession`); upgrading from legacy `<= v1.10.0` per-user installs automatically cleans old `HKCU`/`%LOCALAPPDATA%\Programs\EqnTide` entries while keeping `%APPDATA%\eqntide\EqnTide\config\`.
- **Windows bridge / add-in repair:** Run `scripts\install-bridge-startup.bat` (`-Stop` / `-Uninstall`) or `scripts\install-session-addins.ps1 -Force` from the install directory.
- **Manual add-in sideloading** (paths refer to an installed/extracted package; in a source checkout use `addins/` and `scripts/install/`, and start `eqntide-desktop` or `eqntide-cli --server` first):
  - **Word (Windows):** Copy `word-template/EqnTide.dotm` to `%APPDATA%\Microsoft\Word\STARTUP\` (macro policy must allow loading).
  - **PowerPoint (Windows):** Copy `powerpoint-template/EqnTide.ppam` to `%APPDATA%\Microsoft\AddIns\EqnTide.ppam` and set `Path` + `AutoLoad = 1` (`REG_DWORD`) under `HKCU\Software\Microsoft\Office\16.0\PowerPoint\AddIns\EqnTide` (or run `scripts/install-addin.ps1`).
  - **WPS Office (Windows / Linux):** Copy `wps-addin/` to `<jsaddons>/EqnTide_1.0.0/` and `wps-slides-addin/` to `<jsaddons>/EqnTideSlides_1.0.0/` (`%APPDATA%\Kingsoft\wps\jsaddons\` on Windows; `~/.local/share/Kingsoft/wps/jsaddons/` or `wps_intl` on Linux), register `EqnTide` (`wps`) and `EqnTideSlides` (`wpp`) in `publish.xml` and `authaddin.json` (or run `scripts/install-addin.sh` / `scripts/install-addin.ps1`), and restart WPS Office.

</details>

---

## CLI & Library Usage

```bash
# To Modern MathType (default): writes <input>_mathtype.docx or <dir>_mathtype/
eqntide-cli input.docx
eqntide-cli ./my_documents -o ./my_documents_mathtype

# To OMML: legacy and modern MathType -> Word OMML (-r is shorthand for --to omml)
eqntide-cli input.docx --to omml --math-font "Cambria Math"
eqntide-cli mixed.docx -r

# Run the standalone HTTP bridge for Office/WPS add-ins
eqntide-cli --server
```

| Flag / Option | Description |
| --- | --- |
| `<INPUT>` | Source `.docx` file or directory (scanned recursively). Required unless `--server` is set. |
| `-o, --output <PATH>` | Output `.docx` file or directory path. |
| `--to <mathtype\|omml>` | Smart conversion target (default: `mathtype`). |
| `-r, --to-omml` | Shorthand for `--to omml`. |
| `--math-font <FONT>` | Font applied to converted OMML runs (`<w:rFonts>`) for the OMML target. |
| `--preview <FORMAT>` | Preview image format for MathType mode: `emf` (vector, default) or `png` (raster). |
| `--font-size <auto\|PT>` | Contextual Auto sizing (default), or a fixed equation size for both targets (`4`–`72` pt). |
| `--omml-fallback` | Keep OMML visible via `mc:AlternateContent` with MathType stored in background. |
| `-j, --jobs <N>` | Maximum parallel worker threads (default: all CPU cores). |
| `--error-report-dir <DIR>` | Override directory for privacy-safe error report bundles. |
| `-s, --server` | Start local HTTP bridge (`--host 127.0.0.1`, `--port 17890`). |
| `-v, --verbose` / `-q, --quiet` | Increase progress logging or suppress info output. |

### Rust Library (`eqntide`)

```toml
eqntide = { git = "https://github.com/vananh2801/eqntide.git", tag = "v1.12.1" }
```

```rust
use eqntide::{convert, convert_bytes_to_omml_with, ToOmmlOptions};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let summary = convert("document.docx", "document_mathtype.docx")?;
    println!("To Modern MathType: {}/{}", summary.converted, summary.found);

    let docx_bytes = std::fs::read("document.docx")?;
    let opts = ToOmmlOptions { math_font: Some("Cambria Math".into()), ..ToOmmlOptions::default() };
    let (omml_bytes, _) = convert_bytes_to_omml_with(&docx_bytes, &opts)?;
    std::fs::write("document_omml.docx", omml_bytes)?;
    Ok(())
}
```

See `cargo doc --workspace --no-deps --open` for `Options`, `convert_bytes_with`, and low-level `omml` / `mtef` / `ole` codecs.

---

## Building, Testing & Packaging

All platforms need a stable Rust toolchain via [rustup](https://rustup.rs/), Python 3.11+ (for packaging and VBA builders), and Node.js/npm (for WPS tests). `cargo build` targets `eqntide-cli` by default; pass `--workspace` for the full product or `-p eqntide` for the core library.

### Linux (Fedora / Ubuntu / Debian / LMDE)

**1. One-time setup** (includes build headers, `dpkg-deb`, `rpmbuild`, `readelf`, and `podman` for portable builds; no WebKit required):

```bash
# Fedora
sudo dnf install git gcc gcc-c++ make pkgconf-pkg-config python3 binutils dpkg rpm-build podman \
  fontconfig-devel freetype-devel libX11-devel libXi-devel libXrandr-devel libxkbcommon-devel \
  mesa-libGL-devel wayland-devel

# Ubuntu / Debian / LMDE
sudo apt-get update && sudo apt-get install -y git build-essential pkg-config python3 binutils dpkg rpm podman \
  libfontconfig1-dev libfreetype-dev libx11-dev libxi-dev libxrandr-dev libxkbcommon-dev \
  libgl1-mesa-dev libwayland-dev
```

*Runtime requirements:* OpenGL, X11 or Wayland, XDG Desktop Portal, and `zenity`.

**2. Daily build & tests** (runs natively on host):

```bash
cargo build --workspace --release --locked
./tests/run_all.sh --quick   # Rust workspace + conversion matrix + Python + WPS Node tests
```

**3. Distributable packages (`dist/linux/<version>/` -> `.tar.gz`, `.deb`, `.rpm`):**

```bash
python3 scripts/packaging/build_linux_portable.py
python3 scripts/packaging/package_native.py --target x86_64-unknown-linux-gnu --format all
```

- `build_linux_portable.py` auto-detects `podman` or `docker` and compiles inside a pinned AlmaLinux 9 (`glibc 2.34`) container so one universal package runs on Ubuntu 22.04+, Mint 21+, Debian 12+, LMDE 6/7, RHEL/Rocky/AlmaLinux 9+, Fedora, and Arch.
- `package_native.py` enforces `GLIBC <= 2.34` via `readelf` before staging (pass `--allow-host-glibc` only for same-machine test packages). Use `--format portable`, `deb`, `rpm`, or `all`.

### macOS (Apple Silicon & Intel)

```bash
# Use x86_64-apple-darwin for Intel.
target=aarch64-apple-darwin
rustup target add "$target"
cargo build --workspace --release --locked --target "$target"
python3 scripts/packaging/package_native.py --target "$target" --format portable
```

### Windows

**1. Prerequisites:** Visual Studio C++ Build Tools + Windows SDK (`.cargo/config.toml` links static CRT), Python 3.11+, and NSIS (`makensis`) for the Setup installer.

**2. Build & tests** (Command Prompt or PowerShell; supports default, `--quick`, and `--visual`):

```bat
py -3 -m pip install -r addins/shared/test-requirements.txt
cargo build --workspace --release --locked
.\tests\run_all.bat --quick
```

**3. Package NSIS Setup (`dist/windows/<version>/eqntide-<version>-windows-x64-setup.exe`):**

```powershell
cargo build --workspace --release --locked --target x86_64-pc-windows-msvc
python scripts/packaging/package_native.py --target x86_64-pc-windows-msvc
$version = python scripts/packaging/package_native.py --print-version
makensis "/DPACKAGE_DIR=$((Resolve-Path "dist/windows/$version").Path)" scripts/packaging/installer.nsi
```

### Cross-Build for Windows on Linux

**1. Prerequisites:** `cargo-xwin` (`cargo install cargo-xwin`), the `x86_64-pc-windows-msvc` Rust target (`rustup target add x86_64-pc-windows-msvc`), LLVM/Clang + `lld`, Python 3.11+, and NSIS (`makensis`).

**2. Build & package NSIS Setup (`dist/windows/<version>/eqntide-<version>-windows-x64-setup.exe`):**

```bash
cargo xwin build --workspace --release --locked --target x86_64-pc-windows-msvc
python3 scripts/packaging/package_native.py --target x86_64-pc-windows-msvc
makensis -DPACKAGE_DIR="$(pwd)/dist/windows/$(python3 scripts/packaging/package_native.py --print-version)" scripts/packaging/installer.nsi
```

### Rebuild Office VBA Add-ins & Releases

Run after editing `addins/word/EqnTide.bas`, `addins/powerpoint/EqnTide.bas`, `addins/macos/*.bas`, shared VBA helpers, or embedded Ribbon icons:

```bash
python3 -m pip install -r addins/shared/test-requirements.txt
python3 addins/word/build_dotm.py
python3 addins/powerpoint/build_ppam.py
python3 addins/word/build_dotm.py --macos
python3 addins/powerpoint/build_ppam.py --macos
```

> **CI & release versioning:** Set clean `X.Y.Z` once in root `[workspace.package].version` (all workspace members inherit it). Push `vX.Y.Z` for stable releases or `vX.Y.Z-beta.1` / `vX.Y.Z-rc.1` for prereleases. GitHub Actions (`.github/workflows/ci.yml`, `build-native.yml`, `release.yml`) runs full Rust/Python/WPS/license checks, compiles Linux packages in the pinned AlmaLinux 9 container, smoke-tests `.deb` on Ubuntu 22.04 and Debian 13 (LMDE 7), builds Windows NSIS Setup and both macOS app archives, and publishes all assets with `SHA256SUMS.txt`.

---

## Architecture & Repository Layout

```text
               .docx: OMML + legacy OLE/WMF/EMF + MathType
                                    |
                    Discover equations in story parts
                                    |
               +--------------------+--------------------+
               |                                         |
     To Modern MathType                               To OMML
    (OMML / OLE / metafile)                      (OLE / metafile MTEF;
               |                                  preserve native OMML)
               v                                         v
      MathNode (MathML AST)                     MathNode (MathML AST)
               |                                         |
   MTEF encode + render previews                     OMML encode
               |                                         |
      Equation.DSMT4 + EMF/PNG                        <m:oMath>
               |                                         |
               +--------------------+--------------------+
                                    |
            Rewrite XML & relationships; prune stale parts; write .docx
```

| Path | Description |
| --- | --- |
| `crates/` | Core conversion engine (`eqntide`), structural editor state (`eqntide-editor`), and local HTTP bridge (`eqntide-bridge`). |
| `apps/` | Command-line tool (`cli/`) and desktop equation editor (`desktop/`). |
| `addins/` | Microsoft Word (`.dotm`), PowerPoint (`.ppam`), and WPS Writer/Presentation JS add-ins plus shared VBA builders. |
| `scripts/` | Portable packaging, release validation, NSIS installer, asset icon generation, and add-in install helpers. |
| `tests/` | Shared fixtures, Python packaging/DOTM tests, WPS Node.js tests, and Bash/Batch test runners. |
| `docs/` | Architecture/coding conventions, testing guide, and known issues. |

## Documentation & Known Issues

- **[docs/KNOWN_ISSUES.md](docs/KNOWN_ISSUES.md):** Host-specific caveats, presentation output limits, software renderer fallback, and workarounds.
- **[docs/TESTING.md](docs/TESTING.md):** Focused regression suites (`run_all.sh --quick` / `--visual`), conversion matrix, and visual layout tests.
- **[docs/CODING_CONVENTIONS.md](docs/CODING_CONVENTIONS.md):** Workspace module layout and coding rules for contributors.

---

## Credits & License

EqnTide builds upon specifications and open-source reference work from:
1. [omml-converter](https://github.com/bohdanbodnarenko/omml-converter) (Bohdan Bodnarenko) — forward `.docx` packaging, OLE CFB, and MTEF 5.0 generation.
2. [mathtypejx](https://github.com/a917470154/mathtypejx) & [mathtype_to_mathml](https://github.com/jure/mathtype_to_mathml) (Jure Triglav) — MTEF v3/v5 decoding, WMF `MTra` extraction, and MathType character mappings.
3. Design Science MTEF v3 & v5 specifications, ECMA-376 (§22.1 OMML), Microsoft OpenType `MATH` table specification, Donald E. Knuth's *The TeXbook* (Appendix G), and W3C MathML Core.
4. [STIX Fonts](https://github.com/stipub/stixfonts), [Nunito](https://github.com/googlefonts/nunito), [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono), [Tabler Icons](https://github.com/tabler/tabler-icons), and [Ayu](https://github.com/ayu-theme/ayu-colors) / [Zed Ayu](https://github.com/zed-industries/zed/tree/main/assets/themes/ayu).

- **Source code:** [MIT License](LICENSE).
- **Bundled fonts, icons & third-party notices:** See [NOTICE](NOTICE).
