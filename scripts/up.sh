#!/usr/bin/env bash
# Avvia nxm_server in background (trasporto HTTP) e attende il 'listening' nel log.
# Uso: scripts/up.sh   (da qualsiasi cartella)
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
NXM_BUILD_DIR="${NXM_BUILD_DIR:-$REPO_ROOT/build}"
BIN="${NXM_SERVER_BIN:-$NXM_BUILD_DIR/nxm_server}"
PIDFILE="$NXM_BUILD_DIR/nxm_server.pid"
LOG="$HOME/.nxm/logs/nxm-mcpservers-std/nxm-mcpservers-std.log"

if [ ! -x "$BIN" ]; then
  echo "binario mancante o non eseguibile ($BIN): eseguire scripts/build.sh" >&2
  exit 2
fi

mkdir -p "$(dirname "$PIDFILE")"

if [ -f "$PIDFILE" ]; then
  read -r PID < "$PIDFILE" || true
  if [ -n "${PID:-}" ] && kill -0 "$PID" 2>/dev/null; then
    if grep -q nxm_server <<< "$(ps -o command= -p "$PID" 2>/dev/null || true)"; then
      echo "già avviato (pid $PID)" >&2
      exit 1
    fi
  fi
  rm -f "$PIDFILE"
fi

SIZE_BEFORE=0
if [ -f "$LOG" ]; then
  SIZE_BEFORE="$(wc -c < "$LOG")"
fi

nohup "$BIN" --transport http </dev/null >/dev/null 2>&1 &
PID=$!
echo "$PID" > "$PIDFILE"
chmod 0600 "$PIDFILE"

ELAPSED=0
while [ "$ELAPSED" -lt 10 ]; do
  if ! kill -0 "$PID" 2>/dev/null; then
    rm -f "$PIDFILE"
    echo "processo $PID terminato prima dell'ascolto: vedi $LOG" >&2
    exit 1
  fi
  if [ -f "$LOG" ] && [ "$(wc -c < "$LOG")" -gt "$SIZE_BEFORE" ]; then
    NEW="$(tail -c +$((SIZE_BEFORE + 1)) "$LOG")"
    if grep -q listening <<< "$NEW"; then
      echo "avviato (pid $PID)" >&2
      exit 0
    fi
  fi
  sleep 1
  ELAPSED=$((ELAPSED + 1))
done

rm -f "$PIDFILE"
echo "nessuna riga 'listening' nel log entro 10 s: vedi $LOG" >&2
exit 1
