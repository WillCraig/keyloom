#!/usr/bin/env bash
# Build `crates/keyloom-ffi` into KeyloomFFI.xcframework (iOS, iOS Simulator, macOS)
# and regenerate the UniFFI Swift bindings for `apps/keyloom-apple`.
#
# Usage:
#   bash script/build-xcframework.sh [--profile release|ci|dev] [--targets all|macos]
#
# Requires macOS with Xcode command-line tools and rustup.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

profile="release"
targets="all"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --profile)
      profile="${2:?missing profile value}"
      shift 2
      ;;
    --targets)
      targets="${2:?missing targets value}"
      shift 2
      ;;
    -h|--help)
      sed -n '2,8p' "$0"
      exit 0
      ;;
    *)
      echo "Unknown option: $1" >&2
      exit 2
      ;;
  esac
done

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "error: build-xcframework.sh must be run on macOS (needs xcodebuild)." >&2
  exit 1
fi

export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-14.0}"
export IPHONEOS_DEPLOYMENT_TARGET="${IPHONEOS_DEPLOYMENT_TARGET:-17.0}"

case "$profile" in
  release)
    cargo_profile_args=(--release)
    profile_dir="release"
    ;;
  dev)
    cargo_profile_args=()
    profile_dir="debug"
    ;;
  ci)
    cargo_profile_args=(--profile ci)
    profile_dir="ci"
    ;;
  *)
    echo "error: unsupported profile '$profile' (expected release, ci, or dev)" >&2
    exit 2
    ;;
esac

host_arch="$(uname -m)"
if [[ "$host_arch" == "arm64" ]]; then
  macos_target="aarch64-apple-darwin"
else
  macos_target="x86_64-apple-darwin"
fi
ios_device_target="aarch64-apple-ios"
ios_sim_arm64_target="aarch64-apple-ios-sim"
ios_sim_x86_64_target="x86_64-apple-ios"

build_targets=("$macos_target")
if [[ "$targets" == "all" ]]; then
  build_targets+=("$ios_device_target" "$ios_sim_arm64_target" "$ios_sim_x86_64_target")
elif [[ "$targets" != "macos" ]]; then
  echo "error: unsupported --targets '$targets' (expected all or macos)" >&2
  exit 2
fi

for target in "${build_targets[@]}"; do
  rustup target add "$target"
  echo "==> Building keyloom-ffi ($profile) for $target"
  cargo build -p keyloom-ffi --lib --target "$target" "${cargo_profile_args[@]}"
done

staging="$root/target/xcframework-staging"
rm -rf "$staging"
mkdir -p "$staging/bindings" "$staging/headers"

host_lib="$root/target/$macos_target/$profile_dir/libkeyloom_ffi.a"
echo "==> Generating Swift bindings from $host_lib"
cargo run -p keyloom-ffi --features bindgen --bin uniffi-bindgen -- \
  generate \
  --library "$host_lib" \
  --language swift \
  --out-dir "$staging/bindings"

cp "$staging/bindings/keyloom_ffiFFI.h" "$staging/headers/"
cp "$staging/bindings/keyloom_ffiFFI.modulemap" "$staging/headers/module.modulemap"

swift_out="$root/apps/keyloom-apple/Packages/KeyloomCore/Sources/KeyloomFFI"
framework_out="$root/apps/keyloom-apple/Packages/KeyloomCore/Frameworks/KeyloomFFI.xcframework"
mkdir -p "$swift_out" "$(dirname "$framework_out")"
cp "$staging/bindings/keyloom_ffi.swift" "$swift_out/keyloom_ffi.swift"
rm -rf "$framework_out"

xcframework_args=(
  -library "$host_lib"
  -headers "$staging/headers"
)

if [[ "$targets" == "all" ]]; then
  mkdir -p "$staging/ios-sim"
  lipo -create \
    "$root/target/$ios_sim_arm64_target/$profile_dir/libkeyloom_ffi.a" \
    "$root/target/$ios_sim_x86_64_target/$profile_dir/libkeyloom_ffi.a" \
    -output "$staging/ios-sim/libkeyloom_ffi.a"

  xcframework_args+=(
    -library "$root/target/$ios_device_target/$profile_dir/libkeyloom_ffi.a"
    -headers "$staging/headers"
    -library "$staging/ios-sim/libkeyloom_ffi.a"
    -headers "$staging/headers"
  )
fi

echo "==> Creating $framework_out"
xcodebuild -create-xcframework \
  "${xcframework_args[@]}" \
  -output "$framework_out"

echo "==> Done: $framework_out"
