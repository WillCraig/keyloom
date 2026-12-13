#!/usr/bin/env bash
# Install the Linux libraries GPUI needs to build and run.
#
# With no argument this installs everything, including the X11/screenshot
# stack that script/smoke.sh drives (xvfb, openbox, xdotool, ImageMagick,
# Vulkan software rendering, PIL). Local development wants the full set.
#
# `--link-only` installs just the headers/libraries that compiling and
# linking the workspace (and running its headless tests) need. CI jobs
# that never open a window use it and skip the xvfb/openbox/screenshot
# packages; only the smoke job pays for those.
set -euo pipefail

packages=(
  build-essential
  mold
  cmake
  pkg-config
  libssl-dev
  libfontconfig-dev
  libxkbcommon-dev
  libxkbcommon-x11-dev
  libxcb1-dev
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
