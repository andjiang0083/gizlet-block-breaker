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

# Build release binary
cargo build --release --locked

case "$target" in
    aarch64-unknown-linux-gnu)
        echo "Gizlet OS package (ARM64)"
        # For now, create a placeholder package
        mkdir -p dist/blockbreaker-$version-aarch64-unknown-linux-gnu/bin
        cp target/release/blockbreaker dist/blockbreaker-$version-aarch64-unknown-linux-gnu/bin/
        cat > dist/blockbreaker-$version-aarch64-unknown-linux-gnu/manifest.json <<EOF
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
        echo "Created dist/blockbreaker-$version-aarch64-unknown-linux-gnu.gzl"
        tar -czf dist/blockbreaker-$version-aarch64-unknown-linux-gnu.gzl -C dist/blockbreaker-$version-aarch64-unknown-linux-gnu .
        ;;
    *)
        echo "Unsupported target: $target" >&2
        exit 1
        ;;
esac

echo "Packaging complete"