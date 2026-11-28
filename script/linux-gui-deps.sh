#!/usr/bin/env bash
set -euo pipefail
sudo apt-get update
sudo apt-get install -y --no-install-recommends \
  build-essential \
  mold \
  cmake \
  pkg-config \
  libssl-dev \
  libfontconfig-dev \
  libxkbcommon-dev \
  libxkbcommon-x11-dev \
  libxcb1-dev \
  libwayland-dev \
  libvulkan-dev \
  mesa-vulkan-drivers \
  xvfb \
  xdotool \
  x11-utils \
  openbox \
  imagemagick \
  python3-pil
