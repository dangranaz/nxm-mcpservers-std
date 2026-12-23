#!/usr/bin/env bash
# Copia il progetto in una destinazione pulita e crea un repository git
# con un solo commit e origin verso dangranaz su GitHub. Nessun accesso alla rete.
# La cartella build/, .pi/, AGENTS.md e CONTEXT.md non si copiano.
# Uso: scripts/mirror.sh [--force]   (da qualsiasi cartella)
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

FORCE="no"
if [ "${1:-}" = "--force" ]; then
  FORCE="yes"
fi

DEST="${NXM_MIRROR_DIR:-$HOME/Ai/github_repo/mcpServers/nxm-mcpservers-std}"

# --- prerequisito: identità git (mai modificata) ---------------------------
if ! git config user.name >/dev/null 2>&1 || ! git config user.email >/dev/null 2>&1; then
  echo "identità git mancante: impostare git config user.name e user.email" >&2
  exit 2
fi

# --- prerequisito: sorgente pulito -----------------------------------------
if [ -n "$(git status --porcelain)" ]; then
  echo "sorgente sporco: git status --porcelain non vuoto" >&2
  exit 2
fi

# --- prerequisito: destinazione --------------------------------------------
if [ -e "$DEST" ]; then
  if [ "$FORCE" = "no" ]; then
    echo "destinazione già esistente: $DEST (usa --force)" >&2
    exit 2
  fi
  if [ ! -d "$DEST/.git" ]; then
    echo "--force richiede che $DEST contenga .git" >&2
    exit 2
  fi
  if [ "$(basename "$DEST")" != "nxm-mcpservers-std" ]; then
    echo "--force richiede che il nome finale della destinazione sia nxm-mcpservers-std" >&2
    exit 2
  fi
  rm -rf "$DEST"
fi

# --- destinazione non dentro sorgente né sorgente dentro destinazione ------
case "$DEST" in
  "$REPO_ROOT"|"$REPO_ROOT"/*) echo "destinazione dentro il sorgente" >&2; exit 2 ;;
esac
case "$REPO_ROOT" in
  "$DEST"|"$DEST"/*) echo "sorgente dentro la destinazione" >&2; exit 2 ;;
esac

# --- copia: solo file tracciati, senza AGENTS.md, CONTEXT.md e .pi/ (niente target/, build/, prompts/, .git) ---
if ! git archive HEAD -- . ':(exclude)AGENTS.md' ':(exclude)CONTEXT.md' ':(exclude).pi' >/dev/null 2>&1; then
  echo "git non supporta la pathspec ':(exclude)': impossibile escludere .pi/, AGENTS.md e CONTEXT.md" >&2
  exit 2
fi
mkdir -p "$DEST"
git archive HEAD -- . ':(exclude)AGENTS.md' ':(exclude)CONTEXT.md' ':(exclude).pi' | tar -x -C "$DEST"

# --- controllo di perdite PRIMA del commit ---------------------------------
USERS_PATTERN="$(printf '/%s/' Users)"
LEAKS="$(grep -rFlF -e "$HOME" -e "$USERS_PATTERN" "$DEST" 2>/dev/null || true)"
if [ -n "$LEAKS" ]; then
  echo "perdita di percorso rilevata nei seguenti file:" >&2
  echo "$LEAKS" >&2
  rm -rf "$DEST"
  exit 1
fi

# --- git: repo nuovo, un solo commit, ramo main ----------------------------
cd "$DEST"
git init -b main
git add -A
VERSION="$(grep -m1 '^version' "$REPO_ROOT/crates/nxm_server/Cargo.toml" | cut -d'"' -f2)"
git commit -m "chore: initial import of nxm-mcpservers-std $VERSION"
git remote add origin https://github.com/dangranaz/nxm-mcpservers-std.git

echo "copia creata in $DEST (versione $VERSION, ramo main, origin origin)"
