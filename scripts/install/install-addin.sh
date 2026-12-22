#!/usr/bin/env bash
# ==============================================================================
# EqnTide Add-in Sideloading Script (Linux)
# Registers the WPS Office (Writer & Presentation) add-ins for EqnTide
# ==============================================================================

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"

WPS_ADDIN_DIR="${REPO_DIR}/wps-addin"
WPS_SLIDES_ADDIN_DIR="${REPO_DIR}/wps-slides-addin"
if [[ -f "${SCRIPT_DIR}/../../Cargo.toml" && -d "${SCRIPT_DIR}/../../addins" ]]; then
  REPO_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
  WPS_ADDIN_DIR="${REPO_DIR}/addins/wps-docs"
  WPS_SLIDES_ADDIN_DIR="${REPO_DIR}/addins/wps-slides"
fi

ACTION="install"
if [[ "${1:-}" == "--uninstall" || "${1:-}" == "uninstall" ]]; then
  ACTION="uninstall"
fi

echo "=========================================================="
echo " EqnTide Add-in Installer (${ACTION})"
echo "=========================================================="

OS="$(uname -s)"

ensure_linux_bridge_token() {
  local DATA_DIR="${XDG_DATA_HOME:-${HOME}/.local/share}/eqntide"
  local TOKEN_FILE="${DATA_DIR}/bridge.token"
  mkdir -p "${DATA_DIR}"
  chmod 700 "${DATA_DIR}"
  if [[ ! -s "${TOKEN_FILE}" ]]; then
    python3 -c 'import secrets, sys; sys.stdout.write(secrets.token_hex(32) + "\n")' > "${TOKEN_FILE}"
  fi
  chmod 600 "${TOKEN_FILE}"
  tr -d '\r\n' < "${TOKEN_FILE}"
}

write_wps_token_script() {
  local DEST_DIR="$1"
  local TOKEN="$2"
  local TOKEN_JS="${DEST_DIR}/bridge-token.js"
  python3 - "$TOKEN_JS" "$TOKEN" <<'PY'
import json, os, sys
path, token = sys.argv[1], sys.argv[2]
with open(path, "w", encoding="utf-8") as fh:
    fh.write("// Generated per-user EqnTide bridge token\nwindow.EQNTIDE_BRIDGE_TOKEN = " + json.dumps(token) + ";\n")
os.chmod(path, 0o600)
PY
  local LANGUAGE_FILE="${XDG_DATA_HOME:-${HOME}/.local/share}/eqntide/ui.language"
  if [[ -f "${LANGUAGE_FILE}" ]]; then
    python3 - "${LANGUAGE_FILE}" "${DEST_DIR}/ui-language.js" <<'PYLANG'
import os, sys, tempfile
with open(sys.argv[1], encoding="utf-8") as indicator:
    language = indicator.read().strip()
if language in ("en", "vi", "ru"):
    destination = sys.argv[2]
    staged_path = None
    try:
        with tempfile.NamedTemporaryFile(mode="w", encoding="utf-8", dir=os.path.dirname(destination), delete=False) as staged:
            staged_path = staged.name
            staged.write('// Generated per-user EqnTide UI language\nwindow.EQNTIDE_UI_LANGUAGE = "' + language + '";\n')
        os.replace(staged_path, destination)
    finally:
        if staged_path and os.path.exists(staged_path):
            os.unlink(staged_path)
PYLANG
  fi
}

install_jsaddon_dir() {
  local SRC_DIR="$1"
  local TARGET_DIR="$2"
  local TARGET_VERSION_DIR="$3"
  local LINK_NAME="$4"
  local BRIDGE_TOKEN="$5"

  mkdir -p "${TARGET_DIR}"
  if [[ -d "${TARGET_VERSION_DIR}" && ! -L "${TARGET_VERSION_DIR}" ]]; then
    cp -r "${SRC_DIR}"/* "${TARGET_VERSION_DIR}/"
    write_wps_token_script "${TARGET_VERSION_DIR}" "${BRIDGE_TOKEN}"
  else
    ln -sfn "${LINK_NAME}" "${TARGET_VERSION_DIR}"
  fi
  cp -r "${SRC_DIR}"/* "${TARGET_DIR}/"
  write_wps_token_script "${TARGET_DIR}" "${BRIDGE_TOKEN}"
}

# ------------------------------------------------------------------------------
# Linux Installation (WPS Office JS Add-ins: Writer + Presentation)
# ------------------------------------------------------------------------------
install_linux_wps() {
  local DIRS=(
    "${HOME}/.local/share/Kingsoft/wps/jsaddons"
    "${HOME}/.local/share/Kingsoft/wps_intl/jsaddons"
  )
  local BRIDGE_TOKEN=""
  if [[ "${ACTION}" != "uninstall" ]]; then
    BRIDGE_TOKEN="$(ensure_linux_bridge_token)"
  fi

  for TARGET_BASE in "${DIRS[@]}"; do
    local TARGET_DIR="${TARGET_BASE}/EqnTide"
    local TARGET_VERSION_DIR="${TARGET_BASE}/EqnTide_1.0.0"
    local SLIDES_TARGET_DIR="${TARGET_BASE}/EqnTideSlides"
    local SLIDES_VERSION_DIR="${TARGET_BASE}/EqnTideSlides_1.0.0"
    local LEGACY_DIR="${TARGET_BASE}/MathEditor"
    local LEGACY_VERSION_DIR="${TARGET_BASE}/MathEditor_1.0.0"

    if [[ "${ACTION}" == "uninstall" ]]; then
      for ADDIN_DIR in "${TARGET_DIR}" "${TARGET_VERSION_DIR}" "${SLIDES_TARGET_DIR}" "${SLIDES_VERSION_DIR}" "${LEGACY_DIR}" "${LEGACY_VERSION_DIR}"; do
        if [[ -e "${ADDIN_DIR}" || -L "${ADDIN_DIR}" ]]; then
          echo "--> Removing WPS Add-in from ${ADDIN_DIR}..."
          rm -rf "${ADDIN_DIR}"
        fi
      done
      if [[ -d "${TARGET_BASE}" ]]; then python3 "${SCRIPT_DIR}/configure_wps.py" "${TARGET_BASE}" --uninstall; fi
      echo "✓ EqnTide, EqnTideSlides, and legacy MathEditor WPS add-ins removed."
      continue
    fi

    echo "--> Registering WPS Office JS Add-ins into ${TARGET_BASE}..."
    rm -rf "${LEGACY_DIR}" "${LEGACY_VERSION_DIR}"
    install_jsaddon_dir "${WPS_ADDIN_DIR}" "${TARGET_DIR}" "${TARGET_VERSION_DIR}" "EqnTide" "${BRIDGE_TOKEN}"
    install_jsaddon_dir "${WPS_SLIDES_ADDIN_DIR}" "${SLIDES_TARGET_DIR}" "${SLIDES_VERSION_DIR}" "EqnTideSlides" "${BRIDGE_TOKEN}"

    python3 "${SCRIPT_DIR}/configure_wps.py" "${TARGET_BASE}"

    echo "✓ WPS Writer & Presentation add-ins registered in ${TARGET_BASE}."
  done

  if [[ "${ACTION}" != "uninstall" ]]; then
    echo "ℹ Please completely exit WPS Office (close all windows) and reopen it."
    echo "  The 'EqnTide' tab will now appear on the Writer and Presentation Ribbons."
  fi
}

# ------------------------------------------------------------------------------
# Main Dispatch
# ------------------------------------------------------------------------------
case "${OS}" in
  Linux*)
    install_linux_wps
    ;;
  Darwin*)
    mode=repair
    if [[ "$ACTION" == uninstall ]]; then mode=remove; fi
    exec /Applications/EqnTide.app/Contents/MacOS/eqntide-cli --wps "$mode"
    ;;
  *)
    echo "Unsupported OS: ${OS}. Please use install-addin.ps1 on Windows."
    exit 1
    ;;
esac

echo ""
echo "Done! Make sure EqnTide / local bridge is running on port 17890."
