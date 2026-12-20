#!/usr/bin/env bash
# Build dependencies on GitHub-hosted Ubuntu. This is not part of the app installer.
set -euo pipefail
deps=(
  build-essential patch pkg-config cmake clang libfontconfig1-dev libfreetype6-dev
  libx11-dev libxcb1-dev libxcb-xkb-dev libxkbcommon-dev libxkbcommon-x11-dev
  libwayland-dev libasound2-dev libvulkan-dev fonts-dejavu-core
)
case ${1:-} in
  release)
    deps+=(curl flatpak ostree appstream librsvg2-bin librsvg2-common desktop-file-utils shared-mime-info file)
    ;;
  smoke)
    deps=(flatpak ostree dbus xdg-dbus-proxy desktop-file-utils shared-mime-info
          libvulkan1 libfontconfig1 libxkbcommon-x11-0 libxcb1 fonts-dejavu-core
          mesa-vulkan-drivers libegl1 libegl-mesa0 libgl1-mesa-dri
          xvfb xauth xdotool xclip libxtst6 python3-xlib)
    ;;
esac
# GitHub discards its hosted VM after this job. Skip the daemon restart scan
# there while keeping apt's normal behaviour on developer and self-hosted hosts.
install_env=()
if [[ ${RUNNER_ENVIRONMENT:-} == github-hosted ]]; then
  install_env+=(NEEDRESTART_SUSPEND=1)
fi
sudo apt-get update
sudo "${install_env[@]}" apt-get install -y --no-install-recommends "${deps[@]}"
