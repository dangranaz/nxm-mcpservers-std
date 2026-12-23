#!/usr/bin/env bash
# Prova manuale end-to-end contro Ory Hydra v26.2.0 in Docker.
# Uso: ./scripts/dev-hydra-e2e.sh   (dalla root del repository)
# Esce 0 solo se tutti e 8 i controlli passano.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

HYDRA_IMAGE="oryd/hydra:v26.2.0"
HYDRA_CONTAINER="nxm-hydra-e2e"
HYDRA_HOST="127.0.0.1"
HYDRA_PORT_ADMIN="4444"
HYDRA_PORT_PUBLIC="4445"
SERVER_PORT="8080"
ISSUER="http://${HYDRA_HOST}:${HYDRA_PORT_ADMIN}"
AUDIENCE="http://${HYDRA_HOST}:${SERVER_PORT}/mcp"

HOME_DIR=""
LOG_FILE=""
SERVER_PID=""
TOKEN=""
TOKEN_OTHER=""
CLIENT_SECRET=""
SECRETS_SYSTEM=""
FAILS=0

# --- pulizia (eseguita anche dopo FAIL / Ctrl-C) ---------------------------
cleanup() {
  if [ -n "${SERVER_PID:-}" ] && kill -0 "$SERVER_PID" 2>/dev/null; then
    kill "$SERVER_PID" 2>/dev/null || true
    for _ in 1 2 3 4 5; do
      if ! kill -0 "$SERVER_PID" 2>/dev/null; then break; fi
      sleep 1
    done
    if kill -0 "$SERVER_PID" 2>/dev/null; then
      kill -9 "$SERVER_PID" 2>/dev/null || true
    fi
    wait "$SERVER_PID" 2>/dev/null || true
  fi
  docker stop "$HYDRA_CONTAINER" >/dev/null 2>&1 || true
  if [ -n "${HOME_DIR:-}" ] && [ -d "$HOME_DIR" ]; then
    rm -rf "$HOME_DIR"
  fi
  TOKEN=""
  TOKEN_OTHER=""
  CLIENT_SECRET=""
  SECRETS_SYSTEM=""
}
trap cleanup EXIT INT TERM

# --- output PASS / FAIL -----------------------------------------------------
note() {
  # $1 = nome, $2 = "PASS" o "FAIL", $3 = messaggio opzionale (mai segreti)
  if [ "$2" = "PASS" ]; then
    echo "PASS $1"
  else
    echo "FAIL $1: $3"
    FAILS=$((FAILS + 1))
  fi
}

# --- prerequisiti (altrimenti exit 2, nulla avviato) ------------------------
if ! docker info >/dev/null 2>&1; then
  echo "docker non disponibile: avviare Docker (es. 'orb start') e riprovare" >&2
  exit 2
fi
if ! command -v curl >/dev/null 2>&1 || ! command -v python3 >/dev/null 2>&1; then
  echo "curl e python3 sono richiesti" >&2
  exit 2
fi
# A port is busy when something listens on it. A plain `bind` is not used:
# on macOS it also fails for a few seconds while closed connections sit in
# TIME_WAIT, although Docker can then open the port normally.
port_free() {
  python3 - "$1" <<'PY' >/dev/null 2>&1
import socket, sys
s = socket.socket()
s.settimeout(1)
try:
    s.connect(('127.0.0.1', int(sys.argv[1])))
except OSError:
    sys.exit(0)
s.close()
sys.exit(1)
PY
}
for port in "$HYDRA_PORT_ADMIN" "$HYDRA_PORT_PUBLIC" "$SERVER_PORT"; do
  if ! port_free "$port"; then
    echo "porta 127.0.0.1:$port occupata" >&2
    exit 2
  fi
done

# --- compilazione del binario vero -----------------------------------------
cargo build -q -p nxm_server
SERVER_BIN="$REPO_ROOT/target/debug/nxm_server"

# --- avvio Hydra ------------------------------------------------------------
SECRETS_SYSTEM="$(openssl rand -hex 32)"
docker run -d --rm --name "$HYDRA_CONTAINER" \
  -p "127.0.0.1:${HYDRA_PORT_ADMIN}:${HYDRA_PORT_ADMIN}" \
  -p "127.0.0.1:${HYDRA_PORT_PUBLIC}:${HYDRA_PORT_PUBLIC}" \
  -e DSN=memory \
  -e "SECRETS_SYSTEM=${SECRETS_SYSTEM}" \
  -e "URLS_SELF_ISSUER=${ISSUER}" \
  -e STRATEGIES_ACCESS_TOKEN=jwt \
  "$HYDRA_IMAGE" serve all --dev >/dev/null 2>&1

hydra_ready=0
for _ in $(seq 1 30); do
  if curl -sf "http://${HYDRA_HOST}:${HYDRA_PORT_ADMIN}/health/ready" >/dev/null 2>&1; then
    hydra_ready=1
    break
  fi
  sleep 1
done
if [ "$hydra_ready" -ne 1 ]; then
  echo "Hydra non pronta entro 30 s" >&2
  exit 2
fi

# --- client OAuth -----------------------------------------------------------
CLIENT_JSON="$(docker exec "$HYDRA_CONTAINER" hydra create oauth2-client --endpoint http://127.0.0.1:4445 \
  --grant-type client_credentials \
  --scope mcp:tools \
  --scope other \
  --audience "$AUDIENCE" \
  --token-endpoint-auth-method client_secret_post \
  --format json)"
CLIENT_ID="$(python3 -c 'import json,sys; print(json.load(sys.stdin)["client_id"])' <<< "$CLIENT_JSON")"
CLIENT_SECRET="$(python3 -c 'import json,sys; print(json.load(sys.stdin)["client_secret"])' <<< "$CLIENT_JSON")"

# --- token valido (scope mcp:tools) ----------------------------------------
TOKEN_RESP="$(curl -s -X POST "http://${HYDRA_HOST}:${HYDRA_PORT_ADMIN}/oauth2/token" \
  -d "client_id=${CLIENT_ID}&client_secret=${CLIENT_SECRET}&grant_type=client_credentials&scope=mcp:tools&audience=${AUDIENCE}")"
TOKEN="$(python3 -c 'import json,sys; print(json.load(sys.stdin)["access_token"])' <<< "$TOKEN_RESP")"

# --- home temporanea e config del server -----------------------------------
HOME_DIR="$(mktemp -d)"
echo "$HOME_DIR"
CONFIG="$HOME_DIR/.nxm/config/nxm-mcpservers-std.toml"
mkdir -p "$(dirname "$CONFIG")"
cat > "$CONFIG" <<EOF
[server]
name = "nxm-mcpservers-std"

[workspace]
dir = "$HOME_DIR/ignore"

[http]
bind = "127.0.0.1:${SERVER_PORT}"

[logging]
level = "info"

[auth]
issuer = "${ISSUER}"
audience = "${AUDIENCE}"
jwks_url = "${ISSUER}/.well-known/jwks.json"
required_scopes = ["mcp:tools"]
EOF

LOG_FILE="$HOME_DIR/.nxm/logs/nxm-mcpservers-std/nxm-mcpservers-std.log"
HOME="$HOME_DIR" "$SERVER_BIN" --transport http > "$HOME_DIR/server_stdout.log" 2>&1 &
SERVER_PID=$!

server_listening=0
for _ in $(seq 1 10); do
  if grep -q "listening" "$LOG_FILE" 2>/dev/null; then
    server_listening=1
    break
  fi
  sleep 1
done
if [ "$server_listening" -ne 1 ]; then
  echo "server non in ascolto entro 10 s" >&2
  exit 2
fi

# --- helper: POST /mcp ------------------------------------------------------
HTTP_STATUS=""
HTTP_BODY=""
HTTP_WWW_AUTH=""

mcp_post() {
  local token="$1"
  local bodyfile="$HOME_DIR/mcp_body.txt"
  local headerfile="$HOME_DIR/mcp_headers.txt"
  rm -f "$bodyfile" "$headerfile"
  if [ -z "$token" ]; then
    HTTP_STATUS="$(curl -s -o "$bodyfile" -D "$headerfile" -w "%{http_code}" -X POST -H "Content-Type: application/json" -H "Accept: application/json, text/event-stream" -d '{"jsonrpc":"2.0","method":"echo","params":{"text":"ping"},"id":1}' "http://${HYDRA_HOST}:${SERVER_PORT}/mcp")"
  else
    HTTP_STATUS="$(curl -s -o "$bodyfile" -D "$headerfile" -w "%{http_code}" -X POST -H "Authorization: Bearer $token" -H "Content-Type: application/json" -H "Accept: application/json, text/event-stream" -d '{"jsonrpc":"2.0","method":"echo","params":{"text":"ping"},"id":1}' "http://${HYDRA_HOST}:${SERVER_PORT}/mcp")"
  fi
  HTTP_BODY="$(cat "$bodyfile" 2>/dev/null || true)"
  HTTP_WWW_AUTH="$(grep -i '^www-authenticate:' "$headerfile" 2>/dev/null | head -1 | sed 's/^[^:]*:[ ]*//' | tr -d '\r' || true)"
}

# --- helper: kid di un JWT (header, senza verifica) -------------------------
jwt_kid() {
  python3 - "$1" <<'PY'
import json, base64, sys
t = sys.argv[1]
h = t.split(".")[0]
h += "=" * (-len(h) % 4)
try:
    print(json.loads(base64.urlsafe_b64decode(h)).get("kid", ""))
except Exception:
    print("")
PY
}

# --- controllo 1: metadata --------------------------------------------------
META="$(curl -s "http://${HYDRA_HOST}:${SERVER_PORT}/.well-known/oauth-protected-resource/mcp")"
EXPECTED_META='{"resource":"http://127.0.0.1:8080/mcp","authorization_servers":["http://127.0.0.1:4444"],"scopes_supported":["mcp:tools"],"bearer_methods_supported":["header"]}'
if python3 -c 'import json,sys; sys.exit(0 if json.loads(sys.argv[1])==json.loads(sys.argv[2]) else 1)' "$META" "$EXPECTED_META" 2>/dev/null; then
  note metadata PASS
else
  note metadata FAIL "metadati diversi dall'atteso"
fi

# --- controllo 2: no-token --------------------------------------------------
mcp_post ""
if [ "$HTTP_STATUS" = "401" ] && [ "$HTTP_WWW_AUTH" = 'Bearer resource_metadata="http://127.0.0.1:8080/.well-known/oauth-protected-resource/mcp", scope="mcp:tools"' ]; then
  note no-token PASS
else
  note no-token FAIL "status=${HTTP_STATUS} www-authenticate=${HTTP_WWW_AUTH}"
fi

# --- controllo 3: valid-token -----------------------------------------------
mcp_post "$TOKEN"
if [ "$HTTP_STATUS" = "200" ]; then
  note valid-token PASS
else
  note valid-token FAIL "status=${HTTP_STATUS} atteso=200"
fi

# --- controllo 4: insufficient-scope ----------------------------------------
TOKEN_OTHER_RESP="$(curl -s -X POST "http://${HYDRA_HOST}:${HYDRA_PORT_ADMIN}/oauth2/token" \
  -d "client_id=${CLIENT_ID}&client_secret=${CLIENT_SECRET}&grant_type=client_credentials&scope=other&audience=${AUDIENCE}")"
TOKEN_OTHER="$(python3 -c 'import json,sys; print(json.load(sys.stdin)["access_token"])' <<< "$TOKEN_OTHER_RESP")"
mcp_post "$TOKEN_OTHER"
if [ "$HTTP_STATUS" = "403" ]; then
  note insufficient-scope PASS
else
  note insufficient-scope FAIL "status=${HTTP_STATUS} body=${HTTP_BODY}"
fi

# --- controllo 5: tampered-token --------------------------------------------
TAMPERED="${TOKEN%?}X"
mcp_post "$TAMPERED"
if [ "$HTTP_STATUS" = "401" ]; then
  note tampered-token PASS
else
  note tampered-token FAIL "status=${HTTP_STATUS} body=${HTTP_BODY}"
fi

# --- controllo 6: key-rotation ----------------------------------------------
KID_BEFORE="$(jwt_kid "$TOKEN")"
docker exec "$HYDRA_CONTAINER" hydra create jwks --endpoint http://127.0.0.1:4445 hydra.jwt.access-token --alg RS256 >/dev/null 2>&1
TOKEN_ROT_RESP="$(curl -s -X POST "http://${HYDRA_HOST}:${HYDRA_PORT_ADMIN}/oauth2/token" \
  -d "client_id=${CLIENT_ID}&client_secret=${CLIENT_SECRET}&grant_type=client_credentials&scope=mcp:tools&audience=${AUDIENCE}")"
TOKEN_ROT="$(python3 -c 'import json,sys; print(json.load(sys.stdin)["access_token"])' <<< "$TOKEN_ROT_RESP")"
KID_AFTER="$(jwt_kid "$TOKEN_ROT")"
mcp_post "$TOKEN_ROT"
if [ "$HTTP_STATUS" = "200" ] && [ -n "$KID_BEFORE" ] && [ -n "$KID_AFTER" ] && [ "$KID_BEFORE" != "$KID_AFTER" ] && grep -q "INFO nxm_auth::jwks: JWKS refreshed" "$LOG_FILE"; then
  note key-rotation PASS
else
  note key-rotation FAIL "status=${HTTP_STATUS} kid_before=${KID_BEFORE} kid_after=${KID_AFTER} refreshed=$(grep -c 'JWKS refreshed' "$LOG_FILE" 2>/dev/null || echo 0)"
fi

# --- controllo 7: shutdown --------------------------------------------------
kill "$SERVER_PID" 2>/dev/null || true
shutdown_ok=0
for _ in 1 2 3 4 5; do
  if ! kill -0 "$SERVER_PID" 2>/dev/null; then shutdown_ok=1; break; fi
  sleep 1
done
if [ "$shutdown_ok" -eq 1 ]; then
  wait "$SERVER_PID" 2>/dev/null || true
  if [ $? -eq 0 ]; then
    note shutdown PASS
  else
    note shutdown FAIL "exit diverso da 0"
  fi
else
  kill -9 "$SERVER_PID" 2>/dev/null || true
  wait "$SERVER_PID" 2>/dev/null || true
  note shutdown FAIL "non terminato entro 5 s"
fi
SERVER_PID=""

# --- controllo 8: no-token-in-log -------------------------------------------
if [ -n "$TOKEN" ] && { [ ! -f "$LOG_FILE" ] || [ "$(grep -F -c "$TOKEN" "$LOG_FILE" 2>/dev/null || true)" = "0" ]; }; then
  note no-token-in-log PASS
else
  note no-token-in-log FAIL "token presente nel log"
fi

# --- esito finale -----------------------------------------------------------
if [ "$FAILS" -eq 0 ]; then
  echo "TUTTI I CONTROLLI PASSATI"
  exit 0
else
  echo "${FAILS} controllo/i fallito/i" >&2
  exit 1
fi
