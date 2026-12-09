#!/usr/bin/env bash
set -euo pipefail

dnf install -y \
  gcc make glibc-devel clang-devel \
  git curl wget unzip xz which findutils tar jq ca-certificates \
  pkgconf-pkg-config gtk3-devel xz-devel \
  alsa-lib-devel pipewire-devel pulseaudio-libs-devel opus-devel \
  mesa-libGL-devel rpm-build desktop-file-utils hicolor-icon-theme

required_cmds=(git curl wget unzip xz jq which tar gcc make pkg-config rpmbuild)
missing=0
for cmd in "${required_cmds[@]}"; do
  if ! command -v "$cmd" >/dev/null 2>&1; then
    echo "Missing required command after dnf install: $cmd" >&2
    missing=1
  fi
done
if [ "$missing" -ne 0 ]; then exit 1; fi

echo "Fedora RPM build dependencies installed."
