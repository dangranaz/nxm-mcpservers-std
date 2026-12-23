#!/usr/bin/env bash
# Compila nxm_server in release e installa il binario versionato in $NXM_BUILD_DIR.
# Uso: scripts/build.sh   (da qualsiasi cartella)
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
NXM_BUILD_DIR="${NXM_BUILD_DIR:-$REPO_ROOT/build}"

mkdir -p "$NXM_BUILD_DIR"
chmod 0700 "$NXM_BUILD_DIR"

VERSION="$(grep -m1 '^version' "$REPO_ROOT/crates/nxm_server/Cargo.toml" | cut -d'"' -f2)"
DEST="$NXM_BUILD_DIR/nxm_server-$VERSION"
LINK="$NXM_BUILD_DIR/nxm_server"

if ! RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=~" cargo build --release -p nxm_server; then
  echo "build fallita: cargo build --release -p nxm_server" >&2
  exit 1
fi

REPLACED="no"
if [ -e "$DEST" ]; then
  REPLACED="sostituito"
fi

TMP="$(mktemp "$NXM_BUILD_DIR/.nxm_server.XXXXXX")"
cp "$REPO_ROOT/target/release/nxm_server" "$TMP"
chmod 0755 "$TMP"
mv -f "$TMP" "$DEST"

ln -sfn "nxm_server-$VERSION" "$LINK"

if [ "$REPLACED" = "sostituito" ]; then
  echo "sostituito: $DEST (link $LINK -> nxm_server-$VERSION)" >&2
else
  echo "creato: $DEST (link $LINK -> nxm_server-$VERSION)" >&2
fi
