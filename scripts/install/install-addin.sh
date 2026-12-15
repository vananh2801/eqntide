#!/usr/bin/env bash
# ==============================================================================
# EqnTide Add-in Sideloading Script (Linux & macOS)
# Install WPS add-ins on Linux and both Office suites plus the login bridge on macOS.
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
HOSTS="default"
for option in "$@"; do
  case "${option}" in
    --uninstall|uninstall) ACTION="uninstall" ;;
    --refresh-only) ACTION="refresh" ;;
    --office) HOSTS="office" ;;
    --all) HOSTS="all" ;;
    --wps) HOSTS="wps" ;;
    *) echo "Usage: $0 [--wps|--office|--all] [--uninstall|--refresh-only]" >&2; exit 2 ;;
  esac
done

echo "=========================================================="
echo " EqnTide Add-in Installer (${ACTION})"
echo "=========================================================="

OS="$(uname -s)"
python_cmd=(python3)
if [[ "$OS" == Darwin* ]]; then python_cmd=(/bin/sh "$SCRIPT_DIR/macos-python.sh"); fi

ensure_bridge_token() {
  local DATA_DIR="$1"
  local TOKEN_FILE="${DATA_DIR}/bridge.token"
  mkdir -p "${DATA_DIR}"
  chmod 700 "${DATA_DIR}"
  if [[ ! -s "${TOKEN_FILE}" ]]; then
    "${python_cmd[@]}" -c 'import secrets, sys; sys.stdout.write(secrets.token_hex(32) + "\n")' > "${TOKEN_FILE}"
  fi
  chmod 600 "${TOKEN_FILE}"
  tr -d '\r\n' < "${TOKEN_FILE}"
}

write_wps_token_script() {
  local DEST_DIR="$1"
  local TOKEN="$2"
  local TOKEN_JS="${DEST_DIR}/bridge-token.js"
  "${python_cmd[@]}" - "$TOKEN_JS" "$TOKEN" <<'PY'
import json, os, sys
path, token = sys.argv[1], sys.argv[2]
with open(path, "w", encoding="utf-8") as fh:
    fh.write("// Generated per-user EqnTide bridge token\nwindow.EQNTIDE_BRIDGE_TOKEN = " + json.dumps(token) + ";\n")
os.chmod(path, 0o600)
PY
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

# Preserve profile selection, registration settings, and the existing token.
refresh_jsaddon_dirs() {
  local source_dir="$1" destination
  shift
  for destination in "$@"; do
    if [[ ! -L "${destination}" && -f "${destination}/main.js" ]]; then
      cp -R "${source_dir}"/* "${destination}/"
    fi
  done
}

install_wps_addins() {
  local DATA_DIR="$1"
  shift
  local DIRS=("$@")
  local BRIDGE_TOKEN=""
  if [[ "${ACTION}" == "install" ]]; then
    BRIDGE_TOKEN="$(ensure_bridge_token "${DATA_DIR}")"
  fi

  for TARGET_BASE in "${DIRS[@]}"; do
    local TARGET_DIR="${TARGET_BASE}/EqnTide"
    local TARGET_VERSION_DIR="${TARGET_BASE}/EqnTide_1.0.0"
    local SLIDES_TARGET_DIR="${TARGET_BASE}/EqnTideSlides"
    local SLIDES_VERSION_DIR="${TARGET_BASE}/EqnTideSlides_1.0.0"
    local LEGACY_DIR="${TARGET_BASE}/MathEditor"
    local LEGACY_VERSION_DIR="${TARGET_BASE}/MathEditor_1.0.0"

    if [[ "${ACTION}" == "refresh" ]]; then
      refresh_jsaddon_dirs "${WPS_ADDIN_DIR}" "${TARGET_DIR}" "${TARGET_VERSION_DIR}"
      refresh_jsaddon_dirs "${WPS_SLIDES_ADDIN_DIR}" "${SLIDES_TARGET_DIR}" "${SLIDES_VERSION_DIR}"
      continue
    fi

    if [[ "${ACTION}" == "uninstall" ]]; then
      for ADDIN_DIR in "${TARGET_DIR}" "${TARGET_VERSION_DIR}" "${SLIDES_TARGET_DIR}" "${SLIDES_VERSION_DIR}" "${LEGACY_DIR}" "${LEGACY_VERSION_DIR}"; do
        if [[ -e "${ADDIN_DIR}" || -L "${ADDIN_DIR}" ]]; then
          echo "--> Removing WPS Add-in from ${ADDIN_DIR}..."
          rm -rf "${ADDIN_DIR}"
        fi
      done
      if [[ -d "${TARGET_BASE}" ]]; then "${python_cmd[@]}" "${SCRIPT_DIR}/configure_wps.py" "${TARGET_BASE}" --uninstall; fi
      echo "✓ EqnTide, EqnTideSlides, and legacy MathEditor WPS add-ins removed."
      continue
    fi

    echo "--> Registering WPS Office JS Add-ins into ${TARGET_BASE}..."
    rm -rf "${LEGACY_DIR}" "${LEGACY_VERSION_DIR}"
    install_jsaddon_dir "${WPS_ADDIN_DIR}" "${TARGET_DIR}" "${TARGET_VERSION_DIR}" "EqnTide" "${BRIDGE_TOKEN}"
    install_jsaddon_dir "${WPS_SLIDES_ADDIN_DIR}" "${SLIDES_TARGET_DIR}" "${SLIDES_VERSION_DIR}" "EqnTideSlides" "${BRIDGE_TOKEN}"

    "${python_cmd[@]}" "${SCRIPT_DIR}/configure_wps.py" "${TARGET_BASE}"

    echo "✓ WPS Writer & Presentation add-ins registered in ${TARGET_BASE}."
  done

  if [[ "${ACTION}" == "install" ]]; then
    echo "ℹ Please completely exit WPS Office (close all windows) and reopen it."
    echo "  The 'EqnTide' tab will now appear on the Writer and Presentation Ribbons."
  fi
}

# ------------------------------------------------------------------------------
# Main Dispatch
# ------------------------------------------------------------------------------
case "${OS}" in
  Linux*)
    if [[ "${HOSTS}" == "office" || "${HOSTS}" == "all" ]]; then
      echo 'Microsoft Office installation requires macOS or Windows.' >&2
      exit 2
    fi
    install_wps_addins \
      "${XDG_DATA_HOME:-${HOME}/.local/share}/eqntide" \
      "${HOME}/.local/share/Kingsoft/wps/jsaddons" \
      "${HOME}/.local/share/Kingsoft/wps_intl/jsaddons"
    ;;
  Darwin*)
    if [[ "${HOSTS}" == "default" ]]; then HOSTS="all"; fi
    if [[ "${HOSTS}" == "office" || "${HOSTS}" == "all" ]]; then
      office_installer="${SCRIPT_DIR}/install_office.py"
      if [[ ! -f "${office_installer}" ]]; then
        office_installer="${REPO_DIR}/addins/macos/install_office.py"
      fi
      "${python_cmd[@]}" "${office_installer}" "${ACTION}"
    fi
    if [[ "${HOSTS}" != "office" ]]; then
      install_wps_addins \
        "${HOME}/Library/Application Support/com.eqntide.EqnTide" \
        "${HOME}/Library/Containers/com.kingsoft.wpsoffice.mac/Data/Library/Application Support/Kingsoft/wps/jsaddons" \
        "${HOME}/Library/Application Support/Kingsoft/wps/jsaddons"
    fi
    # The updater refreshes an existing launch agent separately.
    if [[ "${HOSTS}" == "all" ]]; then
      case "${ACTION}" in
        install) bash "${SCRIPT_DIR}/install-bridge-service.sh" ;;
        uninstall) bash "${SCRIPT_DIR}/install-bridge-service.sh" --uninstall ;;
      esac
    fi
    ;;
  *)
    echo "Unsupported OS: ${OS}. Please use install-addin.ps1 on Windows."
    exit 1
    ;;
esac

echo ""
if [[ "${ACTION}" == "install" && "${HOSTS}" != "all" ]]; then
  echo "Make sure the EqnTide bridge is running on port 17890."
fi
echo "Done!"
