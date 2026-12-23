<div align="center">

# nxm-mcpservers-std

[![License](https://img.shields.io/badge/license-PolyForm%20Noncommercial-blue.svg)](LICENSE.md)
[![Rust](https://img.shields.io/badge/Rust-1.100.0-000000?logo=rust&logoColor=white)](https://www.rust-lang.org)
[![MCP](https://img.shields.io/badge/MCP-stdio%20%2B%20Streamable%20HTTP-5A4FCF)](docs/README_ENG.md)
[![Auth](https://img.shields.io/badge/OAuth-2.1-2E7D32)](docs/README_ENG.md)
[![Version](https://img.shields.io/badge/nxm__server-0.11.0-blue)](crates/nxm_server/CHANGELOG.md)

**Standard MCP server in Rust, secure by default — part of the NXM platform**

Italian version: [README_ITA.md](README_ITA.md)

<br>

<picture>
  <source srcset="docs/assets/banner-nexum-ai.webp" type="image/webp">
  <img src="docs/assets/banner-nexum-ai.png" alt="Nexum-AI banner" width="1000" height="553">
</picture>

<br>

`nxm-mcpservers-std` is a Model Context Protocol (MCP) server written in Rust. It talks to
MCP clients over stdio or Streamable HTTP, protects the HTTP transport with OAuth 2.1, and
follows the NXM conventions for configuration, working directory, `.nxmignore` and logs.

- **Repo:** Cargo workspace with four independently versioned crates
- **Protocol:** MCP 2026-07-28 (`server/discover`); legacy clients using `initialize` are served too
- **Transports:** stdio, and Streamable HTTP on `POST /mcp`
- **Authorization:** OAuth 2.1 resource server (JWT access tokens, JWKS, RFC 9728 metadata), on by default
- **Configuration:** `~/.nxm/config/nxm-mcpservers-std.toml`, created with defaults when missing, reloaded live
- **Logs:** `~/.nxm/logs/nxm-mcpservers-std/`, file-only, size-rotated, secrets redacted
- **Current state:** foundation complete; one simulated tool (`echo`). See the [roadmap](docs/ROADMAP_ENG.md)

</div>

## Purpose

`nxm-mcpservers-std` is the generic, standard MCP server of the NXM platform. It provides the
parts every NXM MCP server needs: a typed configuration, a safe logging layer, OAuth 2.1
token validation, and a hardened stdio/HTTP server shell. Specific tools keep their own
working directory and their own `.nxmignore` content.

## Status

Early development (crate versions below 1.0). The foundation is implemented and covered by
tests: configuration, logging, authorization and both transports. The server currently exposes
a single simulated tool, `echo`, used to exercise the whole stack. Details and dates are in
[docs/ROADMAP_ENG.md](docs/ROADMAP_ENG.md).

## Highlights

| Area | What you get |
|------|--------------|
| Transports | stdio (JSON-RPC on stdin/stdout) and Streamable HTTP without sessions |
| Authorization | OAuth 2.1 bearer tokens, JWKS download and key rotation, `WWW-Authenticate` challenges |
| Hardening | `Origin`/`Host` allowlist, body size limit, request and header timeouts, connection limit |
| Configuration | Typed TOML, defaults created on first start, live reload with a 200 ms debounce |
| Logging | Write-only file logs, runtime level changes, rotation, redaction of secrets |
| Lifecycle | Graceful shutdown on SIGTERM and SIGINT, exit code 0 |

## Crates

| Crate | Version | Role |
|-------|---------|------|
| `nxm_config` | 0.8.0 | configuration management |
| `nxm_logs` | 0.3.1 | log management |
| `nxm_auth` | 0.6.0 | OAuth 2.1 authorization |
| `nxm_server` | 0.11.0 | the MCP server |

## Quick start

```bash
cargo build --release -p nxm_server
./target/release/nxm_server                    # stdio
./target/release/nxm_server --transport http   # Streamable HTTP (requires [auth])
```

On first start the server creates its configuration, working directory, `.nxmignore` and
log directory under `~/.nxm/`. Step-by-step: [docs/install/HOW_TO_INSTALL_ENG.md](docs/install/HOW_TO_INSTALL_ENG.md).

## Download

Pre-built binaries are published on the Releases page:
https://github.com/dangranaz/nxm-mcpservers-std/releases

```bash
gh release download --repo dangranaz/nxm-mcpservers-std --pattern 'nxm_server-*' --pattern SHA256SUMS
shasum -a 256 -c SHA256SUMS
chmod +x nxm_server-<version>-macos-arm64
./nxm_server-<version>-macos-arm64
```

Notes:
- Only macOS Apple Silicon (arm64) is provided.
- The binary is not signed or notarized: if the browser puts it in quarantine, run `xattr -d com.apple.quarantine <file>`.
## Configuration (standard)

- Location: `~/.nxm/config/<product_name>.toml` → `~/.nxm/config/nxm-mcpservers-std.toml`.
- If the directory is missing it is created; if the file is missing it is created with the default values.
- Example: [docs/config/config.example.toml](docs/config/config.example.toml). Full reference, coding-agent prompt, `.nxmignore` and logs: [docs/config/CONFIGURATION_ENG.md](docs/config/CONFIGURATION_ENG.md).

## `.nxmignore` (standard)

- The working directory is set in the configuration file (`[workspace] dir`); `.nxmignore` lives there.
- `workspace.dir` accepts one of: `~`, `~/<path>`, or an absolute path (`/…`).
- For this generic tool: `~/.nxm/ignore/nxm-mcpservers-std/.nxmignore`.
- Specific tools use their own working directory with their specific `.nxmignore` content.
- If the directory or the file is missing, the server creates them.
- An existing working directory or `.nxmignore` is never modified.

## Use over stdio

Build and start the server; an MCP client launches it and talks JSON-RPC over stdin/stdout:

```bash
cargo build --release -p nxm_server
./target/release/nxm_server
```

- Tool `echo`: returns `message` unchanged. `message` must be 1 to 1024 characters, without
  control characters except tab and newline; otherwise the tool answers with an error.
- Protocol: MCP 2026-07-28 (`server/discover`); legacy clients using `initialize` are served too.
- On stdio, stdout carries only protocol messages; the server exits with code 0 when stdin closes.
- The server handles SIGTERM and SIGINT for a graceful shutdown on both transports (stdio and HTTP), exiting with code 0 within a few seconds.
- On startup the server prepares its environment before serving: it opens (or creates)
  the log file at `~/.nxm/logs/nxm-mcpservers-std/nxm-mcpservers-std.log` (mode `0600`, directory `0700`),
  creates `~/.nxm/config/nxm-mcpservers-std.toml` and `~/.nxm/ignore/nxm-mcpservers-std/.nxmignore` if they
  are missing, and applies `logging.level` from the configuration.
  If the configuration is invalid, the error is logged and the process exits with code 1.
- While the server runs, a valid change to `logging.level` in the configuration file is applied
  immediately, without restart; an invalid change is logged (`WARN nxm_config::watch`) and the
  previous level stays active.

## Use over HTTP

Build and start the server with the HTTP transport; an MCP client talks JSON-RPC over `POST /mcp`:

```bash
cargo build --release -p nxm_server
./target/release/nxm_server --transport http
```

- Endpoint: `POST /mcp` at `http.bind` from the configuration (default `127.0.0.1:8080`).
- Transport: Streamable HTTP without sessions, JSON responses.
- Defences: `Origin` and `Host` validated (allowlist), request body size limit (1 MiB), allowed methods (`POST` on `/mcp`).
- Security: every response includes `X-Content-Type-Options: nosniff` and `Cache-Control: no-store`.
- Timeout: requests that do not complete within 10 seconds receive `408 Request Timeout` and the connection is closed.
- Connection limits: at most 64 simultaneous connections (`MAX_CONNECTIONS`); a connection that does not complete its headers within 5 seconds (`HEADER_READ_TIMEOUT`) is closed without a response.
- OAuth 2.1 authorization (on by default): the server starts only if `[auth]` is complete (`issuer`, `audience`, `jwks_url`) and the JWKS downloads with at least one usable key; otherwise it exits with code 1 and logs the cause. `POST /mcp` requires a valid `Authorization: Bearer <token>`: no token → `401`, malformed header → `400`, invalid or expired token → `401` `invalid_token`, insufficient scopes → `403` `insufficient_scope`, always with `WWW-Authenticate`.
- Token scopes are read from the `scope` claim (RFC 9068); if absent, from the `scp` claim (array or space-separated string, as in Hydra and Okta).
- Resource metadata (RFC 9728): `GET /.well-known/oauth-protected-resource<audience path>`, without a token (for `audience = "https://mcp.example.com/mcp"`: `/.well-known/oauth-protected-resource/mcp`).
- Key rotation: a token with an unknown `kid` triggers at most one new JWKS download (at least 60 seconds between downloads; concurrent requests share the same download); if the download fails the current keys are kept, without a restart.
- With `--transport stdio` (or no arguments) the stdio server is used as before, without OAuth.

## Development

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-targets
cargo test --doc --workspace
cargo audit
```

- Toolchain pinned in `rust-toolchain.toml` (Rust 1.100.0, edition 2024); `unsafe` code is forbidden.
- `scripts/dev-hydra-e2e.sh` runs manual end-to-end OAuth 2.1 checks against Ory Hydra in Docker (not part of `cargo test`).
- `scripts/build.sh` builds the release binary into `build/` with version and `nxm_server` symlink.
- `scripts/up.sh` starts the HTTP server in the background (pid file in `build/`).
- `scripts/down.sh` stops the server started with `up.sh`.
- `scripts/mirror.sh [--update]` copies the project into a clean destination and creates a git repository with a single commit; with `--update` it syncs an existing copy with one incremental commit on top of existing history (local only, no push).

## Documentation

See [docs/README_ENG.md](docs/README_ENG.md). Installation: [docs/install/HOW_TO_INSTALL_ENG.md](docs/install/HOW_TO_INSTALL_ENG.md). Configuration: [docs/config/CONFIGURATION_ENG.md](docs/config/CONFIGURATION_ENG.md). Project status and plans: [docs/ROADMAP_ENG.md](docs/ROADMAP_ENG.md).

## License

PolyForm Noncommercial License 1.0.0 ([LICENSE.md](LICENSE.md)). Free for noncommercial use. Commercial use requires a separate commercial license from the copyright holder. Full text: https://polyformproject.com/licenses/noncommercial/1.0.0.
