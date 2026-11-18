#!/bin/bash
set -e

MODE="${1:-dev}"

echo "=== Building Zed Ahoy Extension (${MODE} mode) ==="
echo ""

cd "$(dirname "$0")"

# Never copy the grammar into grammars/ ourselves: Zed requires that directory
# to be a git clone of the repository named in extension.toml. A plain copy (or
# a checkout whose origin is GitHub) makes the extension fail with
# "grammar directory already exists, but is not a git clone of ...".
if [ "$MODE" = "dev" ]; then
    echo "1. Removing stale grammar checkout so Zed clones the pinned revision..."
    rm -rf grammars
    echo "   ✓ Ready for Zed to clone"
    echo ""
fi

# Build the extension
echo "2. Building extension WASM..."
cargo build --release --target wasm32-wasip2
cp target/wasm32-wasip2/release/ahoy.wasm extension.wasm
echo "   ✓ Extension built"
echo ""

# For dev mode, ensure symlink
if [ "$MODE" = "dev" ]; then
    echo "3. Setting up development symlink..."
    ZED_EXT_DIR="$HOME/.local/share/zed/extensions/installed/ahoy"
    if [ -L "$ZED_EXT_DIR" ]; then
        echo "   ✓ Already symlinked"
    else
        mkdir -p "$(dirname "$ZED_EXT_DIR")"
        ln -sf "$(pwd)" "$ZED_EXT_DIR"
        echo "   ✓ Symlink created"
    fi
    echo ""
    
    echo "=== Development Build Complete ==="
    echo ""
    echo "Zed will clone the grammar from the revision pinned in extension.toml"
    echo "Restart Zed to reload: pkill -9 zed && zed"
else
    echo "=== Production Build Complete ==="
    echo ""
    echo "Will fetch grammar from GitHub when installed"
    echo "Ready to publish extension.wasm"
fi
