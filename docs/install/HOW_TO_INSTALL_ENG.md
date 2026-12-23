# nxm-mcpservers-std — How to install

Italian version: [HOW_TO_INSTALL_ITA.md](HOW_TO_INSTALL_ITA.md)

This guide takes you from a clean machine to a running, verified server. The product is built from
source; there is no packaged distribution yet (see the [roadmap](../ROADMAP_ENG.md)).
Configuration is covered in [CONFIGURATION_ENG.md](../config/CONFIGURATION_ENG.md).

## 1. Supported platforms and prerequisites

| Item | Requirement | Status |
|------|-------------|--------|
| Operating system | macOS on Apple Silicon | verified (development and tests run here) |
| Operating system | Linux | not verified; the code uses Unix file permissions and signals, so it should work |
| Operating system | Windows | not supported (Unix-only APIs) |
| Rust toolchain | 1.100.0, edition 2024 | pinned in `rust-toolchain.toml`; `rustup` installs it on first build |
| `git` | any recent version | needed to clone |
| C compiler | Xcode Command Line Tools (macOS) or `build-essential` (Linux) | needed by the TLS and crypto dependencies |
| `curl` | any | used in the verification steps |

Optional tools: `shellcheck` (lint the scripts), `cargo-audit` (dependency audit), `openssl` and `python3`
(only to generate a test JWKS), Docker (only for `scripts/dev-hydra-e2e.sh`).

Install Rust with `rustup` if you do not have it:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

## 2. Get the source

```bash
git clone https://github.com/dangranaz/nxm-mcpservers-std.git
cd nxm-mcpservers-std
git switch main        # stable line; develop holds work in progress
```


## 3. Build

The build script compiles the release binary and installs it in `build/`:

```bash
scripts/build.sh
```

Result, for `nxm_server` version `0.11.0`:

| Path | Meaning |
|------|---------|
| `build/nxm_server-0.11.0` | the binary, mode `0755` |
| `build/nxm_server` | symbolic link to the latest binary built |

Running the script again replaces the file of the same version, or creates a new file when the version
changed. Binaries of other versions stay in `build/`, which is not tracked by git. The binary is written
to a temporary file first and then moved into place, so it is never half written.

Manual alternative, without the script:

```bash
cargo build --release -p nxm_server
# binary: target/release/nxm_server
```

The first build compiles all dependencies and can take several minutes (not measured on a clean machine); later builds are incremental.

## 4. First start and what it creates

The server prepares its environment before serving. Nothing needs to be created by hand. On the first
start it creates these paths under your home directory (`$HOME`):

| Path | Type | Mode | Content |
|------|------|------|---------|
| `~/.nxm/config/nxm-mcpservers-std.toml` | file | `0600` | default configuration |
| `~/.nxm/config/` | directory | `0700` | |
| `~/.nxm/ignore/nxm-mcpservers-std/.nxmignore` | file | `0600` | header comment only |
| `~/.nxm/ignore/nxm-mcpservers-std/` | directory | `0700` | the working directory |
| `~/.nxm/logs/nxm-mcpservers-std/nxm-mcpservers-std.log` | file | `0600` | the log |
| `~/.nxm/logs/nxm-mcpservers-std/` | directory | `0700` | |

Existing files are never overwritten. To edit the configuration, see [CONFIGURATION_ENG.md](../config/CONFIGURATION_ENG.md)
and the example [config.example.toml](../config/config.example.toml).

To try the server without touching your real home, run it with another `HOME`:

```bash
HOME="$(mktemp -d)" build/nxm_server --transport http
```

## 5. Run

### 5.1 stdio (default)

An MCP client launches the binary and talks JSON-RPC on stdin and stdout. Register it in your client
with the absolute path of the binary and no arguments:

```json
{
  "mcpServers": {
    "nxm-mcpservers-std": {
      "command": "/absolute/path/to/nxm-mcpservers-std/build/nxm_server",
      "args": []
    }
  }
}
```

The exact file and key names depend on the client. stdio does not use OAuth. The server exits with code 0
when stdin closes.

### 5.2 Streamable HTTP

The HTTP transport requires an OAuth 2.1 Authorization Server. Before the first HTTP start, fill in the
`[auth]` section (`issuer`, `audience`, `jwks_url`) as described in [CONFIGURATION_ENG.md](../config/CONFIGURATION_ENG.md).
Without it the server exits with code 1 and writes the cause to the log.

Start and stop it with the scripts:

```bash
scripts/up.sh      # starts build/nxm_server --transport http in the background
scripts/down.sh    # stops it
```

| Script | Behaviour | Exit codes |
|--------|-----------|------------|
| `up.sh` | starts the server, writes the pid to `build/nxm_server.pid`, waits up to 10 seconds for the `listening` log line | `0` started, `1` already running or failed to start, `2` binary missing (run `scripts/build.sh`) |
| `down.sh` | sends SIGTERM, waits up to 5 seconds, then `kill -9` with a warning; removes the pid file | `0` always; also when nothing was running |

`down.sh` never stops a process whose command does not contain `nxm_server`. The scripts print their
messages on stderr, in Italian (the quoted messages in the troubleshooting table are the real ones). Set `NXM_BUILD_DIR` to use another directory than `build/`, and `NXM_SERVER_BIN` to
start a different binary.

Without the scripts: `build/nxm_server --transport http`. The only accepted arguments are none, or
`--transport stdio`, or `--transport http`.

## 6. Verify

### 6.1 stdio

```bash
printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"check","version":"1"}}}' \
  '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"echo","arguments":{"message":"hello"}}}' \
  | build/nxm_server
```

Expected output, two lines, exit code 0:

```text
{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-06-18","capabilities":{"tools":{}},"serverInfo":{"name":"nxm-mcpservers-std","version":"0.11.0"}}}
{"jsonrpc":"2.0","id":2,"result":{"content":[{"type":"text","text":"hello"}],"isError":false}}
```

### 6.2 HTTP

With the server up and `audience = "http://127.0.0.1:8080/mcp"`:

```bash
# No token: must be 401 with a WWW-Authenticate challenge
curl -si -X POST http://127.0.0.1:8080/mcp | head -3

# Public resource metadata (RFC 9728), no token needed
curl -s http://127.0.0.1:8080/.well-known/oauth-protected-resource/mcp
```

Expected: `HTTP/1.1 401 Unauthorized`, a header `www-authenticate: Bearer resource_metadata="http://127.0.0.1:8080/.well-known/oauth-protected-resource/mcp", scope="mcp:tools"`
(the scope appears when `required_scopes` is set), and a JSON document with `resource`, `authorization_servers`,
`scopes_supported` and `bearer_methods_supported`. For a request with a valid token, get one from your
Authorization Server and send it as `Authorization: Bearer <token>`.

### 6.3 Startup line in the log

```bash
tail -n 5 ~/.nxm/logs/nxm-mcpservers-std/nxm-mcpservers-std.log
```

A healthy HTTP start shows `INFO nxm_server::startup: server started version="0.11.0"` and
`INFO nxm_server::http: listening addr=127.0.0.1:8080`.

### 6.4 Development checks (optional)

```bash
cargo test --workspace --all-targets
scripts/dev-hydra-e2e.sh      # manual OAuth checks against Ory Hydra in Docker; see docs/dev/
```

## 7. Upgrade, rollback and uninstall

Upgrade:

```bash
scripts/down.sh
git pull
scripts/build.sh
scripts/up.sh
```

Your configuration, working directory and logs are kept. Read the `CHANGELOG.md` of each crate for changes
to the configuration.

Rollback: earlier binaries stay in `build/`. Point the link to the version you want and restart:

```bash
scripts/down.sh
ln -sfn nxm_server-0.10.0 build/nxm_server    # example: a version you built before
scripts/up.sh
```

Uninstall: stop the server, then remove what the product created. Check each path before deleting it.

```bash
scripts/down.sh
rm -rf build
rm -f  ~/.nxm/config/nxm-mcpservers-std.toml
rm -rf ~/.nxm/ignore/nxm-mcpservers-std
rm -rf ~/.nxm/logs/nxm-mcpservers-std
```

The `~/.nxm/` directory itself may be shared with other NXM products; leave it in place.

## 8. Troubleshooting

Logs are in `~/.nxm/logs/nxm-mcpservers-std/nxm-mcpservers-std.log`. Nothing is written to stdout or
stderr by the server. A startup error is logged as `ERROR … startup failed error=<cause chain>` and the
process exits with code 1.

| Symptom | Likely cause | What to do |
|---------|--------------|------------|
| `up.sh` exits 2, "binario mancante" | the binary was never built | run `scripts/build.sh` |
| `up.sh` exits 1, "terminato prima dell'ascolto" | invalid configuration, `[auth]` incomplete, JWKS not downloadable, port in use | read the last lines of the log |
| `up.sh` exits 1, "già avviato" | a server is already running | `scripts/down.sh`, then `scripts/up.sh` |
| log: `invalid configuration: http.bind` | `bind` is not a numeric `ip:port`, or it is non-loopback without a complete `[auth]` | fix `[http] bind` or complete `[auth]` |
| log: `insecure file permissions` | the configuration file or its directory is group- or world-writable | `chmod 700 ~/.nxm/config && chmod 600 ~/.nxm/config/nxm-mcpservers-std.toml` |
| log: `configuration file is a symbolic link` | the file or directory is a symlink | replace it with a regular file |
| log: `configuration file too large` | the file exceeds 64 KiB | reduce it |
| every `POST /mcp` answers `401` | no or invalid token | request a token from the Authorization Server with the configured `audience` and scopes |
| `403 insufficient_scope` | the token lacks a scope listed in `required_scopes` | request the missing scope |
| `403` for a request that has a valid token | the `Host` or `Origin` header is not `localhost`, `127.0.0.1` or `::1` | call the server through a loopback name |
| `cargo` reports a different toolchain | `rustup` could not install 1.100.0 | run `rustup toolchain install 1.100.0` |

To share a log for diagnosis, send the last lines of the file. Secrets (bearer tokens, JWTs, `password`,
`secret`, `api_key`, cookie values and similar keys) are replaced with `[REDACTED]` before writing, but read the
excerpt before you send it.
