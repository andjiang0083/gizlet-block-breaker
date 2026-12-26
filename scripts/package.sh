#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

# Read version from gizlet.toml
version=$(grep '^version = ' gizlet.toml | sed 's/version = "\(.*\)"/\1/')

if [[ ! -d dist ]]; then
    mkdir -p dist
fi

target=${1:-aarch64-unknown-linux-gnu}

echo "Building package for target: $target"
echo "Version: $version"

# On Gizlet OS the CI sets GIZLET_RAYLIB_LIB: build against the runtime's
# prebuilt DRM libraylib.so (feature gizlet-os, raylib-sys/nobuild).
# Without it, build a desktop raylib from source.
if [[ -n "${GIZLET_RAYLIB_LIB:-}" ]]; then
    echo "Linking Gizlet runtime raylib from $GIZLET_RAYLIB_LIB"
    cargo build --release --locked --target aarch64-unknown-linux-gnu --features gizlet-os
else
    cargo build --release --locked
fi

case "$target" in
    aarch64-unknown-linux-gnu)
        echo "Gizlet OS package (ARM64)"
        # Create package directory structure
        mkdir -p "dist/blockbreaker-$version-aarch64-unknown-linux-gnu/bin"
        cp target/aarch64-unknown-linux-gnu/release/blockbreaker "dist/blockbreaker-$version-aarch64-unknown-linux-gnu/bin/"
        
        # Copy icon from project root
        if [[ -f icon.png ]]; then
            cp icon.png "dist/blockbreaker-$version-aarch64-unknown-linux-gnu/icon.png"
        fi
        
        # Create manifest.json
        cat > "dist/blockbreaker-$version-aarch64-unknown-linux-gnu/manifest.json" <<EOF
{
  "schema": 1,
  "id": "io.andjiang0083.blockbreaker",
  "name": "Block Breaker",
  "version": "$version",
  "category": "game",
  "description": "Classic block-breaking game",
  "color": "#3b82f6",
  "runtime": 1,
  "icon": "icon.png",
  "target": "aarch64-unknown-linux-gnu",
  "tier": "lite",
  "entry": "bin/blockbreaker"
}
EOF
        
        # Create CHECKSUMS file
        cd "dist/blockbreaker-$version-aarch64-unknown-linux-gnu"
        find . -type f ! -name CHECKSUMS -exec sha256sum {} \; | sed 's|  \./|  |' > CHECKSUMS
        cd ../..
        
        # Create .gzl package (ZIP format) with proper naming for Gizlet Store
        # Naming convention: <id>-<version>-<target>-<tier>.gzl
        cd "dist/blockbreaker-$version-aarch64-unknown-linux-gnu"
        zip -r "../io.andjiang0083.blockbreaker-$version-aarch64-unknown-linux-gnu-lite.gzl" . -x "*.DS_Store"
        cd ../..
        
        echo "Created dist/io.andjiang0083.blockbreaker-$version-aarch64-unknown-linux-gnu-lite.gzl"
        ;;
    *)
        echo "Unsupported target: $target" >&2
        exit 1
        ;;
esac

echo "Packaging complete"