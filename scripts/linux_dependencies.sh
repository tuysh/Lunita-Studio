#!/usr/bin/env bash
# Build dependencies on GitHub-hosted Ubuntu. This is not part of the app installer.
set -euo pipefail
deps=(
  build-essential libfontconfig1-dev libfreetype6-dev
  libx11-dev libxcb1-dev libxcb-xkb-dev libxkbcommon-dev libxkbcommon-x11-dev
  libwayland-dev libasound2-dev libvulkan-dev fonts-dejavu-core
)
if ! command -v pkg-config >/dev/null 2>&1; then
  deps+=(pkg-config)
fi
case ${1:-} in
  release)
    deps+=(ca-certificates curl flatpak ostree appstream librsvg2-bin librsvg2-common desktop-file-utils shared-mime-info file)
    ;;
  smoke)
    deps=(flatpak ostree dbus xdg-dbus-proxy desktop-file-utils shared-mime-info
          libvulkan1 libfontconfig1 libxkbcommon-x11-0 libxcb1 fonts-dejavu-core
          mesa-vulkan-drivers libegl1 libegl-mesa0 libgl1-mesa-dri
          xvfb xauth xdotool xclip libxtst6 python3-xlib)
    ;;
esac

is_installed() {
  dpkg-query -W -f='${db:Status-Abbrev}\n' "$1" 2>/dev/null | grep -q '^ii '
}

missing=()
for pkg in "${deps[@]}"; do
  if is_installed "$pkg" || [[ $pkg == libfreetype6-dev ]] && is_installed libfreetype-dev; then
    continue
  fi
  missing+=("$pkg")
done
if (( ${#missing[@]} == 0 )); then
  exit 0
fi

as_root=()
if (( EUID != 0 )); then
  as_root=(sudo)
fi

# GitHub discards its hosted VM after this job. Skip third-party apt sources,
# translations, DEP-11/command-not-found indexes, per-file dpkg fsync and
# daemon restart scans there while keeping apt's normal behaviour elsewhere.
update_opts=()
install_opts=(-y --no-install-recommends)
install_env=()
ephemeral=false
if [[ ${RUNNER_ENVIRONMENT:-} == github-hosted || ${LUNITA_EPHEMERAL_APT:-} == 1 ]]; then
  ephemeral=true
  install_env+=(DEBIAN_FRONTEND=noninteractive NEEDRESTART_SUSPEND=1)
  install_opts+=(--no-upgrade -o Dpkg::Options::=--force-unsafe-io)
  update_opts+=(
    -o Acquire::Languages=none
    -o Acquire::IndexTargets::deb::DEP-11::DefaultEnabled=false
    -o Acquire::IndexTargets::deb::CNF::DefaultEnabled=false
    -o APT::Update::Post-Invoke-Success=""
  )
  if [[ -f /etc/apt/sources.list.d/ubuntu.sources ]]; then
    update_opts+=(-o Dir::Etc::sourcelist=/etc/apt/sources.list.d/ubuntu.sources -o Dir::Etc::sourceparts=-)
  elif [[ -s /etc/apt/sources.list ]]; then
    update_opts+=(-o Dir::Etc::sourcelist=/etc/apt/sources.list -o Dir::Etc::sourceparts=-)
  fi
fi

"${as_root[@]}" apt-get update "${update_opts[@]}"
"${as_root[@]}" "${install_env[@]}" apt-get install "${install_opts[@]}" "${missing[@]}"

# yeslogic-fontconfig-sys emits cargo:rerun-if-changed=/usr/lib/x86_64-linux-gnu.
# Keep a stable directory mtime on ephemeral builders so installing packages does
# not invalidate cached GPUI artifacts restored by rust-cache.
if [[ $ephemeral == true && -d /usr/lib/x86_64-linux-gnu ]]; then
  "${as_root[@]}" touch -d '2020-01-01T00:00:00Z' /usr/lib/x86_64-linux-gnu
fi
