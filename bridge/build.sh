#!/usr/bin/env bash
# builds the library for both systems into target/bridge
# usage: build.sh [--quick] [out dir], quick rebuilds only changed code and never ships
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
profile=release
if [ "${1:-}" = "--quick" ]; then
	profile=quick
	shift
fi
out="${1:-$root/target/bridge}"
targets=(x86_64-unknown-linux-gnu x86_64-pc-windows-gnu)

# build paths never reach the binary
remaps="--remap-path-prefix=$root=ui --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=dep --remap-path-prefix=$(rustc --print sysroot)=std"

cd "$root"
arguments=()
for target in "${targets[@]}"; do
	arguments+=(--target "$target")
done
RUSTFLAGS="$remaps" CARGO_PROFILE_RELEASE_DEBUG=false CARGO_PROFILE_RELEASE_STRIP=symbols \
	cargo build --quiet --profile "$profile" -p trellis_bridge --lib --target-dir "$root/target/bridge-build" "${arguments[@]}"

mkdir -p "$out"
# unchanged library keeps its time so the mod is not rebuilt for it
install -C -m 644 "target/bridge-build/x86_64-unknown-linux-gnu/$profile/libuicore.so" "$out/libuicore.so"
install -C -m 644 "target/bridge-build/x86_64-pc-windows-gnu/$profile/uicore.dll" "$out/uicore.dll"
