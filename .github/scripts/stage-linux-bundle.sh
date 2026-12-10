#!/usr/bin/env bash
set -euo pipefail

PROFILE_DIR="${1:-target/fullnative}"
BUNDLE="${2:-build/linux/x64/release/bundle}"

required=(
  "${PROFILE_DIR}/Aqloss"
  "${PROFILE_DIR}/libaqloss_rust_core.so"
  "${PROFILE_DIR}/lib/libflutter_linux_gtk.so"
  "${PROFILE_DIR}/data/icudtl.dat"
  "${PROFILE_DIR}/data/flutter_assets"
)
for path in "${required[@]}"; do
  if [ ! -e "${path}" ]; then
    echo "Required build artifact is missing: ${path}" >&2
    echo "Run cargo build with the matching profile first." >&2
    exit 1
  fi
done

rm -rf "${BUNDLE}"
mkdir -p "${BUNDLE}"
cp "${PROFILE_DIR}/Aqloss" "${BUNDLE}/Aqloss"
cp "${PROFILE_DIR}/libaqloss_rust_core.so" "${BUNDLE}/libaqloss_rust_core.so"
cp -a "${PROFILE_DIR}/lib" "${BUNDLE}/lib"
cp -a "${PROFILE_DIR}/data" "${BUNDLE}/data"

echo "Staged Aqloss bundle at ${BUNDLE}"
