#!/usr/bin/env bash
# Install the EqnTide bridge for the current user's graphical login session (Linux systemd / macOS launchd).
set -euo pipefail
script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_dir="$(cd "${script_dir}/.." && pwd)"
if [[ -f "${repo_dir}/../Cargo.toml" && -d "${repo_dir}/../addins" ]]; then
  repo_dir="$(cd "${repo_dir}/.." && pwd)"
fi
if [[ "${repo_dir}" == */Contents/Resources ]]; then
  repo_dir="$(cd "${repo_dir}/../MacOS" && pwd)"
fi
os_name="$(uname -s)"
if [[ "${os_name}" != "Linux" && "${os_name}" != "Darwin" ]]; then
  echo 'This service installer requires Linux (systemd) or macOS (launchd).' >&2
  exit 1
fi
cli_bin="${EQNTIDE_CLI_BIN:-${repo_dir}/eqntide-cli}"
if [[ ! -x "$cli_bin" ]]; then cli_bin="${repo_dir}/target/release/eqntide-cli"; fi
if [[ ! -x "$cli_bin" ]] && command -v eqntide-cli >/dev/null; then cli_bin="$(command -v eqntide-cli)"; fi
desktop_bin="${EQNTIDE_DESKTOP_BIN:-${repo_dir}/eqntide-desktop}"
if [[ ! -x "$desktop_bin" ]]; then desktop_bin="${repo_dir}/target/release/eqntide-desktop"; fi
if [[ ! -x "$desktop_bin" ]] && command -v eqntide-desktop >/dev/null; then desktop_bin="$(command -v eqntide-desktop)"; fi

if [[ "${os_name}" == "Darwin" ]]; then
  plist_dir="${HOME}/Library/LaunchAgents"
  plist_label="com.eqntide.bridge"
  plist_path="${plist_dir}/${plist_label}.plist"
  gui_domain="gui/$(id -u)"
  if [[ "${1:-}" == "--uninstall" ]]; then
    launchctl bootout "${gui_domain}/${plist_label}" 2>/dev/null || true
    rm -f "${plist_path}"
    exit 0
  fi
  if [[ ! -x "${cli_bin}" || ! -x "${desktop_bin}" ]]; then
    echo 'Build eqntide-cli in release mode and install EqnTide Desktop first.' >&2
    exit 1
  fi
  write_plist() {
    /bin/sh "$script_dir/macos-python.sh" - "${plist_label}" "${cli_bin}" "${desktop_bin}" "$(dirname "${cli_bin}")" <<'PY'
import plistlib, sys
label, cli, desktop, workdir = sys.argv[1:5]
payload = {
    "Label": label,
    "ProgramArguments": [cli, "--server"],
    "WorkingDirectory": workdir,
    "EnvironmentVariables": {"EQNTIDE_DESKTOP_BIN": desktop},
    "RunAtLoad": True,
    "KeepAlive": {"SuccessfulExit": False},
    "ThrottleInterval": 3,
}
sys.stdout.buffer.write(plistlib.dumps(payload))
PY
  }
  if [[ "${1:-}" == "--print-unit" ]]; then write_plist; exit 0; fi
  # Do not ask launchd to keep retrying a blocked or incompatible binary.
  if ! "${cli_bin}" --version >/dev/null; then
    echo "Cannot run ${cli_bin}. Verify the download and check Privacy & Security before retrying setup." >&2
    exit 1
  fi
  # Resolve Python and serialize before touching a working launch agent.
  plist_xml="$(write_plist)"
  if [[ "${1:-}" == "--ensure" && -f "${plist_path}" ]] && cmp -s <(printf '%s\n' "$plist_xml") "${plist_path}"; then
    launchctl bootstrap "${gui_domain}" "${plist_path}" 2>/dev/null || true
    launchctl kickstart -k "${gui_domain}/${plist_label}" 2>/dev/null || true
    exit 0
  fi
  mkdir -p "${plist_dir}"
  launchctl bootout "${gui_domain}/${plist_label}" 2>/dev/null || true
  printf '%s\n' "$plist_xml" > "${plist_path}"
  launchctl bootstrap "${gui_domain}" "${plist_path}"
  launchctl kickstart -k "${gui_domain}/${plist_label}"
  exit 0
fi

unit_dir="${HOME}/.config/systemd/user"
if [[ "${1:-}" == "--uninstall" ]]; then
  systemctl --user disable --now eqntide.service 2>/dev/null || true
  # Offline users may have no user bus; remove our known enablement link too.
  rm -f "${unit_dir}/graphical-session.target.wants/eqntide.service" "${unit_dir}/eqntide.service"
  systemctl --user daemon-reload 2>/dev/null || true
  exit 0
fi
if [[ ! -x "${cli_bin}" || ! -x "${desktop_bin}" ]]; then
  echo 'Build eqntide-cli in release mode and install EqnTide Desktop first.' >&2
  exit 1
fi
write_unit() {
cat <<EOF
[Unit]
Description=EqnTide local bridge for Office and WPS
PartOf=graphical-session.target
After=graphical-session.target

[Service]
Type=simple
ExecStart="${cli_bin}" --server
WorkingDirectory=$(dirname "${cli_bin}")
Environment="EQNTIDE_DESKTOP_BIN=${desktop_bin}"
Restart=on-failure
RestartSec=3

[Install]
WantedBy=graphical-session.target
EOF
}
if [[ "${1:-}" == "--print-unit" ]]; then write_unit; exit 0; fi
if [[ "${1:-}" == "--ensure" && -f "${unit_dir}/eqntide.service" ]] && cmp -s <(write_unit) "${unit_dir}/eqntide.service"; then
  systemctl --user daemon-reload
  systemctl --user enable --now eqntide.service
  exit 0
fi
mkdir -p "${unit_dir}"
systemctl --user disable --now matheditor.service 2>/dev/null || true
write_unit > "${unit_dir}/eqntide.service"
systemctl --user daemon-reload
systemctl --user enable eqntide.service
systemctl --user restart eqntide.service
systemctl --user status eqntide.service --no-pager
