#!/usr/bin/env bash
# Ferma nxm_server avviato con scripts/up.sh.
# Uso: scripts/down.sh   (da qualsiasi cartella)
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
NXM_BUILD_DIR="${NXM_BUILD_DIR:-$REPO_ROOT/build}"
PIDFILE="$NXM_BUILD_DIR/nxm_server.pid"

if [ ! -f "$PIDFILE" ]; then
  echo "non avviato" >&2
  exit 0
fi

read -r PID < "$PIDFILE" || true

if [ -z "${PID:-}" ] || ! kill -0 "$PID" 2>/dev/null; then
  rm -f "$PIDFILE"
  echo "non avviato" >&2
  exit 0
fi

if ! grep -q nxm_server <<< "$(ps -o command= -p "$PID" 2>/dev/null || true)"; then
  rm -f "$PIDFILE"
  echo "pid file orfano (pid $PID non è nxm_server)" >&2
  exit 0
fi

kill "$PID" 2>/dev/null || true
ELAPSED=0
while [ "$ELAPSED" -lt 5 ]; do
  if ! kill -0 "$PID" 2>/dev/null; then
    break
  fi
  sleep 1
  ELAPSED=$((ELAPSED + 1))
done
if kill -0 "$PID" 2>/dev/null; then
  echo "processo $PID non terminato entro 5 s: kill -9" >&2
  kill -9 "$PID" 2>/dev/null || true
fi
rm -f "$PIDFILE"
echo "fermato (pid $PID)" >&2
exit 0
