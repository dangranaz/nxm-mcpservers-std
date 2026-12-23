#!/usr/bin/env bash
# Copia il progetto in una destinazione pulita e crea un repository git
# con un solo commit e origin verso dangranaz su GitHub. Nessun accesso alla rete.
# La cartella build/, .pi/, AGENTS.md e CONTEXT.md non si copiano.
# Uso: scripts/mirror.sh [--force|--update]   (da qualsiasi cartella)
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

FORCE="no"
UPDATE="no"
for arg in "$@"; do
  case "$arg" in
    --force) FORCE="yes" ;;
    --update) UPDATE="yes" ;;
    *) echo "argomento sconosciuto: $arg" >&2; exit 2 ;;
  esac
done
if [ "$FORCE" = "yes" ] && [ "$UPDATE" = "yes" ]; then
  echo "--force e --update non si combinano" >&2
  exit 2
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
  if [ "$FORCE" = "no" ] && [ "$UPDATE" = "no" ]; then
    echo "destinazione già esistente: $DEST (usa --force)" >&2
    exit 2
  fi
  if [ "$UPDATE" = "yes" ]; then
    if [ ! -d "$DEST/.git" ]; then
      echo "--update richiede che $DEST contenga .git" >&2
      exit 2
    fi
    if [ "$(git -C "$DEST" rev-parse --abbrev-ref HEAD)" != "main" ]; then
      echo "--update richiede che la copia sia sul ramo main" >&2
      exit 2
    fi
    if [ -n "$(git -C "$DEST" status --porcelain)" ]; then
      echo "--update richiede working tree pulito nella copia" >&2
      exit 2
    fi
    if [ "$(git -C "$DEST" config --get remote.origin.url)" != "https://github.com/dangranaz/nxm-mcpservers-std.git" ]; then
      echo "--update richiede origin = https://github.com/dangranaz/nxm-mcpservers-std.git" >&2
      exit 2
    fi
    if ! git -C "$DEST" config --local user.name >/dev/null 2>&1 || ! git -C "$DEST" config --local user.email >/dev/null 2>&1; then
      echo "--update richiede identità locale nella copia (git -C <dest> config --local user.name/email)" >&2
      exit 2
    fi
  else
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

SOURCE_LAST="$(git -C "$REPO_ROOT" rev-parse HEAD)"
USERS_PATTERN="$(printf '/%s/' Users)"

if [ "$UPDATE" = "yes" ]; then
  if [ ! -e "$DEST" ]; then
    echo "copia inesistente: $DEST (creala prima con scripts/mirror.sh)" >&2
    exit 2
  fi
  # --- update: sincronizza con rsync e commit incrementale ---
  TMP="$(mktemp -d)"
  git archive HEAD -- . ':(exclude)AGENTS.md' ':(exclude)CONTEXT.md' ':(exclude).pi' | tar -x -C "$TMP"

  # controllo di perdite sulla temporanea
  LEAKS="$(grep -rFlF -e "$HOME" -e "$USERS_PATTERN" "$TMP" 2>/dev/null || true)"
  if [ -n "$LEAKS" ]; then
    echo "perdita di percorso rilevata nei seguenti file:" >&2
    echo "$LEAKS" >&2
    rm -rf "$TMP"
    exit 1
  fi

  rsync -a --delete --exclude=/.git "$TMP/" "$DEST/"
  rm -rf "$TMP"

  cd "$DEST"
  git add -A
  if [ -z "$(git status --porcelain)" ]; then
    echo "nessuna modifica"
    exit 0
  fi

  SUBJECT="$(git -C "$REPO_ROOT" log -1 --format=%s)"
  LAST_MARKER="$(git -C "$DEST" config --local nxm.mirror.last 2>/dev/null || true)"
  if [ -n "$LAST_MARKER" ]; then
    COMMITS="$(git -C "$REPO_ROOT" log --format=%s "$LAST_MARKER..HEAD" | head -20)"
  else
    COMMITS="$(git -C "$REPO_ROOT" log --format=%s -1)"
  fi

  BODY=""
  while IFS= read -r line; do
    BODY="$BODY
- $line"
  done <<< "$COMMITS"

  if grep -qi -e "$USERS_PATTERN" -e "$HOME" -e '.pi/' -e 'AGENTS.md' -e 'CONTEXT.md' -e gitlab -e ainexum <<< "${SUBJECT}${BODY}"; then
    SUBJECT="chore: sync with source"
    BODY=""
  fi

  git -c user.name="$(git -C "$DEST" config --local user.name)" -c user.email="$(git -C "$DEST" config --local user.email)" commit -m "$SUBJECT" -m "$BODY"
  git -C "$DEST" config --local nxm.mirror.last "$SOURCE_LAST"

  echo "copia aggiornata in $DEST (commit $SOURCE_LAST)"
else
  # --- create: repo nuovo, un solo commit, ramo main ----------------------------
  mkdir -p "$DEST"
  git archive HEAD -- . ':(exclude)AGENTS.md' ':(exclude)CONTEXT.md' ':(exclude).pi' | tar -x -C "$DEST"

  # controllo di perdite PRIMA del commit
  LEAKS="$(grep -rFlF -e "$HOME" -e "$USERS_PATTERN" "$DEST" 2>/dev/null || true)"
  if [ -n "$LEAKS" ]; then
    echo "perdita di percorso rilevata nei seguenti file:" >&2
    echo "$LEAKS" >&2
    rm -rf "$DEST"
    exit 1
  fi

  cd "$DEST"
  git init -b main
  git add -A

  # identità per creazione
  if [ -n "${NXM_MIRROR_AUTHOR_NAME:-}" ] && [ -n "${NXM_MIRROR_AUTHOR_EMAIL:-}" ]; then
    git config --local user.name "$NXM_MIRROR_AUTHOR_NAME"
    git config --local user.email "$NXM_MIRROR_AUTHOR_EMAIL"
  fi

  VERSION="$(grep -m1 '^version' "$REPO_ROOT/crates/nxm_server/Cargo.toml" | cut -d'"' -f2)"
  git commit -m "chore: initial import of nxm-mcpservers-std $VERSION"
  git remote add origin https://github.com/dangranaz/nxm-mcpservers-std.git
  git config --local nxm.mirror.last "$SOURCE_LAST"

  echo "copia creata in $DEST (versione $VERSION, ramo main, origin origin)"
fi
