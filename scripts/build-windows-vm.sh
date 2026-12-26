#!/usr/bin/env bash
# Build the VM test copies. Keep Portable in its own directory so its
# feather-data folder doesn't switch the regular executable to portable mode.
set -euo pipefail
cd "$(dirname "$0")/.."
share="${FEATHER_VM_SHARE:-$HOME/VMShare}"
target=x86_64-pc-windows-gnu
binary="${CARGO_TARGET_DIR:-target}/$target/release/feather.exe"
bundle="${FEATHER_FFMPEG_DIR:-$PWD/target/video-helper/bundle}"
export FEATHER_FFMPEG_DIR="$bundle"
export RUSTFLAGS="${RUSTFLAGS:--D warnings}"
[[ -d "$share" ]] || { echo "VM share unavailable at $share" >&2; exit 1; }
build=(cargo build --locked --release --target "$target" -p feather-ui)
if [[ "${1:-}" == "--portable" ]]; then
    "${build[@]}" --features portable
    install -Dm755 "$binary" "$share/Portable/Feather-Portable.exe"
    cmp "$binary" "$share/Portable/Feather-Portable.exe"
fi
"${build[@]}"
# Windows can't distinguish old lowercase build names on a Linux share.
if [[ -f "$share/feather.exe" && ! -e "$share/Feather.exe" ]]; then
    mv "$share/feather.exe" "$share/Feather.exe"
fi
install -m755 "$binary" "$share/Feather.exe"
cmp "$binary" "$share/Feather.exe"
if [[ -f "$bundle/feather-ffmpeg.exe" && -f "$bundle/feather-ffmpeg-LICENSE.txt" ]]; then
    install -m755 "$bundle/feather-ffmpeg.exe" "$share/"
    install -m644 "$bundle/feather-ffmpeg-LICENSE.txt" "$share/"
fi
echo "Verified Windows build at $share/Feather.exe"
if [[ -x "$PWD/scripts/sync-windows-vm.sh" ]]; then
    "$PWD/scripts/sync-windows-vm.sh" || echo "Note: VM sync skipped (VM not running or guest agent unavailable)."
fi
