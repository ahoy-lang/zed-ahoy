#!/bin/bash
set -e

MODE="${1:-dev}"

echo "=== Building Zed Ahoy Extension (${MODE} mode) ==="
echo ""

cd "$(dirname "$0")"

# Zed requires grammars/ahoy to be a git clone of the repository named in
# extension.toml, and it loads grammars/ahoy.wasm directly. Build both here so
# a plain restart picks up the grammar (a plain copy or a GitHub-origin clone
# makes Zed refuse with "grammar directory ... already exists, but is not a
# git clone of ...").
if [ "$MODE" = "dev" ]; then
    grammar_repo=$(awk '
        /^\[grammars\.ahoy\]/ { in_grammar = 1; next }
        in_grammar && /^repository = / { gsub(/^repository = "|"$/, ""); print; exit }
    ' extension.toml)
    grammar_rev=$(awk '
        /^\[grammars\.ahoy\]/ { in_grammar = 1; next }
        in_grammar && /^rev = / { gsub(/^rev = "|"$/, ""); print; exit }
    ' extension.toml)

    echo "1. Preparing grammar checkout..."
    if [ -d grammars/ahoy ]; then
        origin=$(git -C grammars/ahoy remote get-url origin 2>/dev/null || true)
        if [ "$origin" != "$grammar_repo" ]; then
            echo "   ✓ Removing stale checkout ($origin)"
            rm -rf grammars/ahoy
        fi
    fi
    if [ ! -d grammars/ahoy/.git ]; then
        mkdir -p grammars
        git clone -q "$grammar_repo" grammars/ahoy
    fi
    if ! git -C grammars/ahoy cat-file -e "$grammar_rev^{commit}" 2>/dev/null; then
        git -C grammars/ahoy fetch -q origin
    fi
    git -C grammars/ahoy checkout -q "$grammar_rev"

    if command -v tree-sitter >/dev/null 2>&1; then
        (cd grammars/ahoy && tree-sitter build --wasm >/dev/null)
        cp grammars/ahoy/tree-sitter-ahoy.wasm grammars/ahoy.wasm
        echo "   ✓ Grammar wasm built"
    elif [ ! -f grammars/ahoy.wasm ]; then
        echo "   ✗ tree-sitter CLI not found and grammars/ahoy.wasm is missing"
        exit 1
    fi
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
    echo "Grammar checkout and wasm are ready; restart Zed to reload"
    echo "Restart Zed to reload: pkill -9 zed && zed"
else
    echo "=== Production Build Complete ==="
    echo ""
    echo "Will fetch grammar from GitHub when installed"
    echo "Ready to publish extension.wasm"
fi
