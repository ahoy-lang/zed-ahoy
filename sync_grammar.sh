#!/usr/bin/env bash
# Regenerate the grammar, validate every query, pin the revision in
# extension.toml, drop Zed's compiled-grammar cache, and rebuild the extension.
#
# Zed does not watch an installed grammar. If you change grammar.js or a .scm
# query, run this and restart Zed; otherwise it keeps using the previous
# compiled grammar, which can silently disable highlighting (an invalid query
# is enough to make the whole highlight query fail).
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
grammar_dir="$(cd "$here/../tree-sitter-ahoy" && pwd)"
cache_root="${XDG_CONFIG_HOME:-$HOME/.config}/zed/extensions/ahoy"

echo "→ Regenerating grammar..."
(cd "$grammar_dir" && tree-sitter generate)

echo "→ Building parser for query validation..."
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
cc -shared -fPIC "$grammar_dir/src/parser.c" -I "$grammar_dir/src" -o "$tmp/ahoy.so"

echo "→ Validating queries..."
for q in "$grammar_dir"/queries/*.scm; do
  # tree-sitter query exits non-zero on an invalid node type or capture.
  TREE_SITTER_LIBDIR="$tmp" tree-sitter query "$q" "$grammar_dir/test_outline.ahoy" >/dev/null 2>&1 || {
    echo "✗ invalid query: $q" >&2
    TREE_SITTER_LIBDIR="$tmp" tree-sitter query "$q" "$grammar_dir/test_outline.ahoy" >&2 || true
    exit 1
  }
done

echo "→ Pinning grammar revision..."
# The extension uses a file:// grammar URL for local development, so the
# revision must point at a commit that contains the working tree changes.
(cd "$grammar_dir"
  git add grammar.js queries src/grammar.json src/node-types.json src/parser.c
  if ! git diff --cached --quiet; then
    git -c user.name="${GIT_AUTHOR_NAME:-Ahoy Dev}" \
        -c user.email="${GIT_AUTHOR_EMAIL:-dev@ahoy.local}" \
        commit -m "grammar: regenerate grammar and validate queries" >/dev/null
  fi
  rev="$(git rev-parse HEAD)"
  cd "$here"
  python3 - "$rev" <<'PY'
import re, sys
rev = sys.argv[1]
p = "extension.toml"
s = open(p).read()
s = re.sub(r'rev = "[0-9a-f]+"', f'rev = "{rev}"', s)
open(p, "w").write(s)
PY
)

echo "→ Clearing the stale grammar checkout..."
# Zed requires grammars/ahoy to be a git clone of the repository named in
# extension.toml. Copying the working tree there (or leaving a clone whose
# origin is GitHub) makes Zed refuse to build the grammar entirely.
rm -rf "$here/grammars"

echo "→ Syncing language queries used by Zed..."
for q in highlights outline brackets folds indents locals; do
  cp "$grammar_dir/queries/$q.scm" "$here/languages/ahoy/$q.scm"
done

echo "→ Clearing Zed's compiled grammar cache..."
rm -rf "$cache_root" "$here/grammars"

echo "→ Building extension..."
"$here/build.sh" dev

echo
echo "Done. Restart Zed to load the new grammar."
