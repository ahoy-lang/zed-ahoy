# Ahoy Extension for Zed

This extension adds support for the Ahoy programming language to the [Zed editor](https://zed.dev).

## Features

- **Syntax Highlighting**: Full syntax highlighting for Ahoy code using Tree-sitter
- **Language Server (LSP)**: Full IDE features powered by ahoy-lsp
  - Real-time diagnostics (syntax error checking)
  - Autocomplete (keywords, operators, types)
  - Go-to-definition (Ctrl+Click or F12)
  - Hover information (type info and documentation)
  - Document outline (Ctrl+Shift+O)
  - Code actions / Quick fixes (Ctrl+.)
  - Semantic token highlighting (enable `"semantic_tokens": "combined"` in Zed settings)
- **Run Buttons**: Run the program from `program` declarations, top-level scripts, or function declarations
- **Code Folding**: Fold functions, loops, conditionals, and other blocks
- **Bracket Matching**: Automatic bracket, brace, and parenthesis matching
- **Indentation**: Smart indentation support
- **Formatting**: `editor:format` / `Alt+Shift+F` formats the document with the same formatter as `ahoy-bin -format`
- **Debugging**: Breakpoints, stepping and variable inspection for `.ahoy` files via Zed's built-in CodeLLDB / GDB adapters
- **Vim Text Objects**: Function/type/comment text objects for Vim-mode motions
- **Screen Sharing Redactions**: Literal values in declarations and object pairs are redacted

A function-level run button calls that function directly: the runnable captures
the function name and the task passes it as `ahoy-bin -f ... -call <name> -r`.
The compiler synthesizes a temporary `main` that calls the function, so the
file's own `main` and top-level statements are not executed. Functions with
required parameters cannot be run this way; the compiler reports that clearly.

## Debugging

The compiler's `-debug-info` flag builds with gcc/clang `-g -O0` and emits DWARF
line tables that point at the original `.ahoy` source, so a breakpoint set in an
Ahoy buffer resolves to the generated executable.

Open an `.ahoy` file and run `debugger: start` (`F4`), or click the run button
next to `program` / a top-level statement. The extension's debug locator turns
the **Run File** task into a debug scenario: it adds `-debug-info` to the build,
then launches the resulting binary. CodeLLDB is preferred; on Linux you can
also pick **GDB** (GDB 14.1+ is required by Zed).

Notes:

- The generated runtime C is mapped to a synthetic `<ahoy-generated>` file, and
  the CodeLLDB config tells LLDB to skip Ahoy's runtime helpers and system
  libraries. The generated per-statement location stores are attributed to the
  previous Ahoy line so they don't create extra stepping stops, so the
  debugger's highlighted line and the line recorded for crash reports agree
  on every `.ahoy` statement.
- The build step uses `ahoy-bin -no-run`, so the program is not launched before
  the debugger attaches. This keeps large projects such as Bell fast to start
  and avoids running interactive programs twice.
- Debug builds require gcc or clang. TCC 0.9.27 only emits STABS debug info,
  which CodeLLDB (LLDB) does not read, so TCC cannot provide source-level
  breakpoints for the Zed debugger. `ahoy-sea-compiler` does not emit DWARF
  either (it is listed as a future enhancement in its README).
- Zed scrolls to and highlights the active debug line, but it deliberately
  leaves your text cursor where you put it. There is no Zed setting or
  extension API that makes the cursor follow the debugger (checked in Zed
  1.30.x). To make the two visually distinct, override the debug-line colors:

```json
{
  "theme_overrides": {
    "One Dark": {
      "editor.debugger_active_line.background": "#3a2d5c",
      "debugger.accent": "#ffcc66"
    }
  }
}
```

  Clicking the active frame in the debug panel's call stack jumps to that
  source location, and `debugger: run to cursor` makes execution catch up to
  where your cursor already is.
- Alternatively, add an adapter-specific config to your project's
  `.zed/debug.json`:

```json
[
  {
    "label": "Debug Ahoy file",
    "adapter": "CodeLLDB",
    "request": "launch",
    "program": "$ZED_WORKTREE_ROOT/output/$ZED_STEM",
    "cwd": "$ZED_WORKTREE_ROOT",
    "build": {
      "command": "ahoy-bin",
      "args": ["-f", "$ZED_FILE", "-debug-info", "-no-run"]
    }
  }
]
```

## Formatting

With `ahoy-lsp` available in `PATH`, run Zed's `editor:format` command
(`Alt+Shift+F` by default) on a `.ahoy` buffer. It returns a full-document
edit produced by the shared Ahoy formatter, so it is identical to running:

```bash
ahoy-bin -f file.ahoy -format
```

The LSP advertises `documentFormattingProvider`, and the extension automatically
starts it for Ahoy files. If the command does nothing, confirm the buffer's
language is **Ahoy** and that the log does not show a query or LSP error:

```bash
tail -f ~/.local/share/zed/logs/Zed.log | grep -i ahoy
```

## Quick Installation

```bash
cd /path/to/zed-ahoy
./install_to_zed.sh
```

This will:
1. Build the extension for wasm32-wasip2
2. Install it to `~/.local/share/zed/extensions/installed/ahoy`
3. Check if ahoy-lsp is installed

Then restart Zed and open any `.ahoy` file!

## Prerequisites

### 1. Install ahoy-lsp (Language Server)

The LSP provides all the smart IDE features. Install it first, either from
the [ahoy-lsp release](https://github.com/ahoy-lang/ahoy-lsp/releases) or
from a checkout:

```bash
cd ../ahoy-lsp
make install
```

This installs `~/.local/bin/ahoy-lsp` as a **symlink** to the repository
binary, so later builds update the same command automatically. Never copy the
binary: a copy goes stale on the next build.

Verify installation:
```bash
which ahoy-lsp
readlink -f "$(which ahoy-lsp)"
ahoy-lsp --version
```

### 2. Install Rust toolchain

```bash
# Install Rust if not already installed
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Add wasm target
rustup target add wasm32-wasip2
```

## Manual Installation

If the script doesn't work, follow these steps:

### Build the Extension

```bash
cd zed-ahoy
cargo build --release --target wasm32-wasip2
cp target/wasm32-wasip2/release/ahoy.wasm extension.wasm
```

### Install to Zed

```bash
mkdir -p ~/.local/share/zed/extensions/installed
ln -sf $(pwd) ~/.local/share/zed/extensions/installed/ahoy
```

### Restart Zed

Completely quit and restart Zed (not just reload window).

## Verifying Installation

Open any `.ahoy` file in Zed and check:

1. **Bottom-right status bar** should show:
   - Language: **"Ahoy"**
   - Server: **"ahoy-lsp"** (after a few seconds)

2. **Test LSP features:**
   - Create a syntax error → should see red underline
   - Type `fu` + Ctrl+Space → should show autocomplete
   - Ctrl+Click on a variable → should jump to definition
   - Hover over a symbol → should show type info

## Testing

Use the included test files:

```bash
zed simple_test.ahoy
```

This file contains examples of:
- Valid and invalid syntax (for diagnostics)
- Variables and functions (for go-to-definition)
- Comments explaining how to test each feature

## Troubleshooting

### No LSP / No autocomplete

1. **Check ahoy-lsp is installed:**
   ```bash
   which ahoy-lsp
   ```
   If not found, install it from the `ahoy-lsp` repository or release

2. **Check Zed logs:**
   ```bash
   tail -f ~/.local/share/zed/logs/Zed.log
   ```
   Look for errors related to "ahoy" or "lsp"

3. **Verify extension is installed:**
   ```bash
   ls -la ~/.local/share/zed/extensions/installed/ahoy
   ```

4. **Rebuild and reinstall:**
   ```bash
   cd zed-ahoy
   ./install_to_zed.sh
   # Restart Zed
   ```

See `LSP_DEBUG.md` for comprehensive troubleshooting guide.

### No syntax highlighting

Highlighting is disabled entirely if one query references a node the grammar no
longer has; Zed logs:

```text
Error loading highlights query
    Query error at ...: Invalid node type ...
```

Regenerate and re-pin the grammar, then restart Zed:

```bash
cd zed-ahoy
./sync_grammar.sh
```

The script validates every query before installing it.

### Syntax highlighting works but no LSP

This means tree-sitter is working but the language server isn't connected.

1. Check that `languages/ahoy/config.toml` contains:
   ```toml
   language_servers = ["ahoy-lsp"]
   ```

2. Rebuild the extension:
   ```bash
   ./install_to_zed.sh
   ```

3. Restart Zed completely

### Extension not loading

1. Make sure you have the wasm32-wasip2 target:
   ```bash
   rustup target add wasm32-wasip2
   ```

2. Rebuild:
   ```bash
   cargo clean
   cargo build --release --target wasm32-wasip2
   cp target/wasm32-wasip2/release/ahoy.wasm extension.wasm
   ```

3. Check the symlink exists:
   ```bash
   ls -la ~/.local/share/zed/extensions/installed/ahoy
   ```

## File Extension

The extension recognizes files with the `.ahoy` extension.

## Release

Extension version 0.3.0. Releases use the shared Ahoy dev tag scheme
(`dev-YYYY-MM`, with letter suffixes for same-month fixes); `dev-2026-12` is
the current tag and pins the matching `tree-sitter-ahoy` revision.

## Development

See `LSP_DEBUG.md` for detailed debugging information.

### Building

```bash
cargo build --release --target wasm32-wasip2
cp target/wasm32-wasip2/release/ahoy.wasm extension.wasm
```

### Testing Changes

After making changes:
```bash
./install_to_zed.sh
# Ctrl+Shift+P → "zed: reload window"
```

## Documentation

- `LSP_DEBUG.md` - Comprehensive LSP troubleshooting guide
- `simple_test.ahoy` - Test file for LSP features
- [ahoy-lsp README](https://github.com/ahoy-lang/ahoy-lsp#readme) - server
  features, build and editor setup
- [tree-sitter-ahoy](https://github.com/ahoy-lang/tree-sitter-ahoy) - grammar
  pinned by `extension.toml`

## Contributing

Contributions are welcome! Please feel free to submit a Pull Request.

## License

MIT

## Grammar / highlighting changes

Zed compiles the tree-sitter grammar once and then keeps using that compiled
copy. A grammar or query change does **not** hot-reload, and one invalid
query file (for example a reference to a removed node type) can make the whole
highlight query fail with no visible error.

Use this after editing `grammar.js` or any `.scm` query:

```bash
./sync_grammar.sh
```

It regenerates the parser, validates every query, commits the grammar, pins
that revision in `extension.toml`, prepares a valid `grammars/ahoy` git
checkout, builds `grammars/ahoy.wasm`, and rebuilds the extension. Restart Zed
afterwards.

Do not copy `tree-sitter-ahoy/` into `zed-ahoy/grammars/ahoy` by hand. Zed
requires that directory to be a git clone of the repository named in
`extension.toml`; a plain copy makes Zed log
`grammar directory ... already exists, but is not a git clone of ...` and the
language never loads (so no highlighting appears at all).

For a published extension, replace the `file://` grammar repository in
`extension.toml` with the GitHub URL and push the pinned revision.
