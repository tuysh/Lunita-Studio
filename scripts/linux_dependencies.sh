#!/usr/bin/env bash
# Build dependencies on GitHub-hosted Ubuntu. This is not part of the app installer.
set -euo pipefail
deps=(
  build-essential patch poppler-utils pkg-config cmake clang libpango1.0-dev libcairo2-dev libfontconfig1-dev libfreetype6-dev
  libx11-dev libxcb1-dev libxcb-xkb-dev libxkbcommon-dev libxkbcommon-x11-dev
  libwayland-dev libasound2-dev libvulkan-dev fonts-dejavu-core
)
case ${1:-} in
  release)
    deps+=(curl flatpak ostree appstream librsvg2-bin librsvg2-common desktop-file-utils shared-mime-info file)
    ;;
  smoke)
    deps=(flatpak ostree dbus xdg-dbus-proxy desktop-file-utils shared-mime-info
          libvulkan1 libpangocairo-1.0-0 libfontconfig1 libxkbcommon-x11-0 libxcb1 fonts-dejavu-core
          mesa-vulkan-drivers libegl1 libegl-mesa0 libgl1-mesa-dri
          xvfb xauth xdotool xclip libxtst6 python3-xlib)
    ;;
esac
# Keep normal apt behaviour for developers. Hosted runners already provide
# a compiler and some of the desktop libraries. Only install missing packages.
if [[ ${RUNNER_ENVIRONMENT:-} != github-hosted ]]; then
  sudo apt-get update
  sudo apt-get install -y --no-install-recommends "${deps[@]}"
  exit 0
fi

declare -A installed=()
while read -r package status; do
  if [[ "$status" == installed ]]; then
    installed[$package]=1
  fi
done < <(dpkg-query -W -f='${Package} ${db:Status-Status}\n')
missing=()
for package in "${deps[@]}"; do
  if [[ -z ${installed[$package]:-} ]]; then
    missing+=("$package")
  fi
done
if (( ${#missing[@]} )); then
  sudo apt-get update -o Acquire::Languages=none \
    -o Acquire::IndexTargets::deb::DEP-11::DefaultEnabled=false \
    -o Acquire::IndexTargets::deb::CNF::DefaultEnabled=false
  sudo NEEDRESTART_SUSPEND=1 DEBIAN_FRONTEND=noninteractive \
    apt-get install -y --no-install-recommends "${missing[@]}"
fi

# yeslogic-fontconfig-sys 6.0.2 tracks the entire system library directory.
# On the stock Ubuntu builder, use Cargo's links override only when pkg-config
# confirms the exact same dynamic link flags. Leave other configurations alone.
if [[ ${1:-} != smoke && ! -e .cargo/config.toml && ! -e .cargo/config &&
      -z ${RUST_FONTCONFIG_DLOPEN:-} && $(uname -m) == x86_64 ]] &&
   grep -A1 -Fx 'name = "yeslogic-fontconfig-sys"' Cargo.lock | grep -Fxq 'version = "6.0.2"'; then
  read -ra flags <<< "$(pkg-config --libs fontconfig)"
  if [[ "${flags[*]}" == '-lfontconfig -lfreetype' ]]; then
    mkdir -p .cargo
    printf '%s\n' '[target.x86_64-unknown-linux-gnu.fontconfig]' \
      'rustc-link-lib = ["fontconfig", "freetype"]' > .cargo/config.toml
    echo 'Using verified system Fontconfig linkage'
  fi
fi
