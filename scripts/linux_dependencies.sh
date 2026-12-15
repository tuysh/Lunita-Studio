#!/usr/bin/env bash
# Build dependencies on GitHub-hosted Ubuntu. This is not part of the app installer.
set -euo pipefail
deps=(
  build-essential pkg-config cmake clang libfontconfig1-dev libfreetype6-dev
  libx11-dev libxcb1-dev libxcb-xkb-dev libxkbcommon-dev libxkbcommon-x11-dev
  libwayland-dev libasound2-dev libvulkan-dev fonts-dejavu-core
)
if [[ ${1:-} == release ]]; then
  deps+=(dpkg-dev rpm cpio desktop-file-utils shared-mime-info file
         mesa-vulkan-drivers xvfb xauth xdotool xclip libxtst6)
fi
sudo apt-get update
sudo apt-get install -y --no-install-recommends "${deps[@]}"
