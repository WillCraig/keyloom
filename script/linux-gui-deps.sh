#!/usr/bin/env bash
# Install the Linux libraries the Keyloom desktop app needs to build and run.
#
# With no argument this installs everything, including the extra runtime
# graphics packages (Vulkan software rendering and X11 screenshot tooling) and
# the wgpu-native v29 headers/library the native Blood ui renderer links.
# Local development wants the full set.
#
# `--link-only` installs just the headers/libraries that compiling and
# linking the Blood package (and running its headless tests) need. CI jobs
# that never open a window use it and skip the extra runtime packages.
set -euo pipefail

packages=(
  build-essential
  clang
  cmake
  pkg-config
  libssl-dev
  libfontconfig-dev
  libfreetype-dev
  libharfbuzz-dev
  libdbus-1-dev
  libxkbcommon-dev
  libxkbcommon-x11-dev
  libxcb1-dev
  libxcb-randr0-dev
  libxcb-shm0-dev
  libxcb-xfixes0-dev
  libwayland-dev
  libvulkan-dev
)

if [[ "${1:-}" != "--link-only" ]]; then
  packages+=(
    mesa-vulkan-drivers
    xvfb
    xdotool
    x11-utils
    openbox
    imagemagick
    python3-pil
    unzip
  )
fi

sudo apt-get update
sudo apt-get install -y --no-install-recommends "${packages[@]}"

# The native Blood ui renderer uses wgpu-native v29. Headless CI jobs install
# with --link-only and build the stub or CLI-only binary, so they skip this.
if [[ "${1:-}" != "--link-only" ]]; then
  wgpu_version="29.0.1.1"
  case "$(uname -sm)" in
    "Linux x86_64") wgpu_asset="wgpu-linux-x86_64-release.zip" ;;
    "Linux aarch64") wgpu_asset="wgpu-linux-aarch64-release.zip" ;;
    *) echo "linux-gui-deps: no wgpu-native archive for $(uname -sm)" >&2; exit 1 ;;
  esac
  wgpu_tmp="$(mktemp -d)"
  trap 'rm -rf "$wgpu_tmp"' EXIT
  curl -fsSL "https://github.com/gfx-rs/wgpu-native/releases/download/v${wgpu_version}/${wgpu_asset}" -o "$wgpu_tmp/wgpu.zip"
  unzip -q "$wgpu_tmp/wgpu.zip" -d "$wgpu_tmp/dist"
  sudo install -d /usr/local/include/webgpu /usr/local/lib
  sudo install -m 644 "$wgpu_tmp/dist/include/webgpu/webgpu.h" "$wgpu_tmp/dist/include/webgpu/wgpu.h" /usr/local/include/webgpu/
  sudo install -m 755 "$wgpu_tmp/dist/lib/libwgpu_native.so" /usr/local/lib/
  if command -v ldconfig >/dev/null 2>&1; then sudo ldconfig; fi
fi
