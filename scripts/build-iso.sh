#!/usr/bin/env bash
set -Eeuo pipefail

ROOT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
BUILD_DIR="${ROOT_DIR}/build"
LOG_FILE="${BUILD_DIR}/live-build.log"
APP_OVERLAY="${ROOT_DIR}/config/includes.chroot/usr/bin/apinos-system-manager"
ISOLINUX_STAGE="${ROOT_DIR}/config/includes.chroot/root/isolinux"
ISOLINUX_BIN_STAGED=0
VESAMENU_STAGED=0
CREATED_BUILD_USER=0
BUILD_USER="apinos-builder"

if [[ "${EUID}" -ne 0 ]]; then
  echo "Run this script as root." >&2
  exit 1
fi

for tool in lb debootstrap xorriso dpkg awk cargo pkg-config runuser useradd userdel; do
  if ! command -v "${tool}" >/dev/null 2>&1; then
    echo "Missing required tool: ${tool}" >&2
    exit 1
  fi
done

if ! pkg-config --exists gtk4; then
  echo "GTK4 development files are required (install libgtk-4-dev)." >&2
  exit 1
fi

if [[ -e "${APP_OVERLAY}" ]]; then
  echo "Refusing to overwrite an existing System Manager overlay: ${APP_OVERLAY}" >&2
  exit 1
fi

mkdir -p "${BUILD_DIR}"
cd "${ROOT_DIR}"

exec > >(tee -a "${LOG_FILE}") 2>&1
log() {
  printf '[%s] %s\n' "$(date -u '+%Y-%m-%dT%H:%M:%SZ')" "$*"
}
cleanup() {
  rm -f -- "${APP_OVERLAY}"
  if (( ISOLINUX_BIN_STAGED )); then
    rm -f -- "${ISOLINUX_STAGE}/isolinux.bin"
  fi
  if (( VESAMENU_STAGED )); then
    rm -f -- "${ISOLINUX_STAGE}/vesamenu.c32"
  fi
  rmdir -- "${ISOLINUX_STAGE}" 2>/dev/null || true
  if (( CREATED_BUILD_USER )); then
    userdel "${BUILD_USER}" 2>/dev/null || true
    groupdel "${BUILD_USER}" 2>/dev/null || true
  fi
}
on_error() {
  status=$?
  log "ERROR: command failed at line ${BASH_LINENO[0]} (exit ${status})."
  exit "${status}"
}
trap cleanup EXIT
trap on_error ERR

log "Starting ApinOS ISO build."
log "Build directory: ${BUILD_DIR}"

# Compile as an unprivileged account. Only the final binary is copied into the ISO tree.
if ! id "${BUILD_USER}" >/dev/null 2>&1; then
  useradd --system --user-group --no-create-home --home-dir /nonexistent --shell /usr/sbin/nologin "${BUILD_USER}"
  CREATED_BUILD_USER=1
fi

CARGO_HOME_DIR="${BUILD_DIR}/cargo-home"
CARGO_TARGET_DIR="${BUILD_DIR}/cargo-target"
install -d -m 0755 -o "${BUILD_USER}" -g "${BUILD_USER}" "${CARGO_HOME_DIR}" "${CARGO_TARGET_DIR}"

log "Compiling ApinOS System Manager as unprivileged user ${BUILD_USER}."
runuser -u "${BUILD_USER}" -- env \
  HOME="${CARGO_HOME_DIR}" \
  CARGO_HOME="${CARGO_HOME_DIR}" \
  CARGO_TARGET_DIR="${CARGO_TARGET_DIR}" \
  cargo build \
    --locked \
    --manifest-path "${ROOT_DIR}/apps/apinos-system-manager/Cargo.toml" \
    --release

install -D -m 0755 "${CARGO_TARGET_DIR}/release/apinos-system-manager" "${APP_OVERLAY}"

# Refuse to overwrite files supplied by the repository or a previous manual staging step.
if [[ -e "${ISOLINUX_STAGE}/isolinux.bin" || -e "${ISOLINUX_STAGE}/vesamenu.c32" ]]; then
  echo "Refusing to overwrite existing ISOLINUX staging files in ${ISOLINUX_STAGE}." >&2
  exit 1
fi

ISOLINUX_BIN="$(dpkg -L isolinux | awk '/\/isolinux\.bin$/ { print; exit }')"
VESAMENU_C32="$(dpkg -L syslinux-common | awk '/\/vesamenu\.c32$/ { print; exit }')"
if [[ -z "${ISOLINUX_BIN}" || ! -s "${ISOLINUX_BIN}" || -z "${VESAMENU_C32}" || ! -s "${VESAMENU_C32}" ]]; then
  echo "Required ISOLINUX boot files were not found." >&2
  dpkg -L isolinux syslinux-common | grep -E 'isolinux\.bin|vesamenu\.c32' || true
  exit 1
fi

install -d -m 0755 "${ISOLINUX_STAGE}"
install -m 0644 "${ISOLINUX_BIN}" "${ISOLINUX_STAGE}/isolinux.bin"
ISOLINUX_BIN_STAGED=1
install -m 0644 "${VESAMENU_C32}" "${ISOLINUX_STAGE}/vesamenu.c32"
VESAMENU_STAGED=1

# GitHub's contents API does not preserve executable bits.
find config/hooks/normal -maxdepth 1 -type f -name '*.hook.chroot' -exec chmod 0755 {} +

log "Stage 1/2: configure Debian Trixie live-build."
lb config \
  --mode debian \
  --ignore-system-defaults \
  --distribution trixie \
  --initsystem systemd \
  --architectures amd64 \
  --binary-images iso-hybrid \
  --debian-installer false \
  --security false \
  --archive-areas "main contrib non-free non-free-firmware" \
  --mirror-bootstrap https://deb.debian.org/debian \
  --mirror-chroot https://deb.debian.org/debian \
  --mirror-binary https://deb.debian.org/debian \
  --bootappend-live "boot=live components nocomponents=lightdm,sudo quiet splash console=tty0 console=ttyS0,115200 systemd.log_target=console systemd.show_status=1 username=apin" \
  --iso-application "ApinOS" \
  --iso-volume "APINOS"

log "Stage 2/2: run live-build exactly once. Detailed output follows."
lb build

log "live-build finished. Checking generated ISO."
shopt -s nullglob
images=("${ROOT_DIR}"/*.iso)
if (( ${#images[@]} != 1 )); then
  echo "Expected exactly one ISO in ${ROOT_DIR}; found ${#images[@]}." >&2
  exit 1
fi

install -d "${BUILD_DIR}"
if [[ -e "${BUILD_DIR}/apinos-amd64.iso" ]]; then
  echo "Refusing to overwrite an existing build/apinos-amd64.iso." >&2
  exit 1
fi
mv -- "${images[0]}" "${BUILD_DIR}/apinos-amd64.iso"

test -s "${BUILD_DIR}/apinos-amd64.iso"
log "ISO created successfully: ${BUILD_DIR}/apinos-amd64.iso"
log "ISO size: $(du -h "${BUILD_DIR}/apinos-amd64.iso" | awk '{print $1}')"
