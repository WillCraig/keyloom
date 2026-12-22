#!/usr/bin/env bash
# Install the Linux libraries the Keyloom desktop app needs to build and run.
#
# With no argument this installs everything, including the extra runtime
# graphics packages (Vulkan software rendering and X11 screenshot tooling).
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
  )
fi

sudo apt-get update
sudo apt-get install -y --no-install-recommends "${packages[@]}"
