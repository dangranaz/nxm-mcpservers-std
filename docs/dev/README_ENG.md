# Development Flag `nxm_sec`

> **For local development only.** This feature is documented exclusively in `docs/dev/` and does **not** appear in public READMEs, the configuration example, or the default file created on first run.

## Purpose

The `nxm_sec` key (default `true`) allows disabling the OAuth 2.1 checks of the HTTP transport to work locally without an Authorization Server.

With `nxm_sec = false` and `--transport http`: the JWKS is not downloaded, `/mcp` answers without a token and the metadata route (`/.well-known/oauth-protected-resource…`) does not exist (`404`). The `[auth]` section, if present, is ignored. With `nxm_sec = true` (the default) the HTTP server instead **does not start** if `[auth]` is incomplete or the JWKS cannot be downloaded.

## Activation Rules

`nxm_sec = false` is accepted **only if both** conditions are true:

1. **Development build** (`debug_assertions` enabled, i.e., `cargo build` or `cargo run` without `--release`).
2. **HTTP bind on loopback** (`http.bind` = `127.0.0.1:<port>` or `[::1]:<port>`; `localhost` is not accepted: a numeric IP is required).

In all other cases the configuration is rejected at startup:

| `nxm_sec` | Build | `http.bind` | Result |
|-----------|-------|-------------|--------|
| `false`   | dev   | loopback    | ✅ OK |
| `false`   | dev   | non-loopback | ❌ Error on `nxm_sec` |
| `false`   | release | any | ❌ Error on `nxm_sec` |
| `true`    | any   | loopback    | ✅ OK |
| `true`    | any   | non-loopback | ✅ OK if `[auth]` is configured, otherwise ❌ error on `http.bind` |

## Configuration Example

```toml
nxm_sec = false

[server]
name = "nxm-mcpservers-std"

[workspace]
dir = "~/.nxm/ignore/nxm-mcpservers-std"

[http]
bind = "127.0.0.1:8080"

[logging]
level = "info"

[auth]
# With nxm_sec = false this section is ignored (no JWKS, no token)
```

## Startup Behavior

When `nxm_sec = false` is active, the server writes a warning line to the log:

```
WARN nxm_server::startup: security disabled (nxm_sec=false), development only
```

This line is emitted **only at startup**. A change to `nxm_sec` in the configuration file at runtime is **not** detected or applied (the watcher only reloads `logging.level`).

## Developer Notes

- The flag disables **only** the OAuth validation. All other security checks (Origin/Host allowlist, body limits, timeouts, security headers) remain always active.
- `nxm_sec` is not serialized in the file when it is `true` (default), so the file created by `load_or_create` does not contain it.
- The `[auth]` section is now empty (`deny_unknown_fields`); `[auth]\nenabled = false` causes a parse error.

## Real authorization server test (Hydra)

Manual script: `scripts/dev-hydra-e2e.sh`.

Prerequisites: Docker running (`orb start`), `curl` and `python3`.

Command: `./scripts/dev-hydra-e2e.sh`

Eight checks (in this order): `metadata`, `no-token`, `valid-token`, `insufficient-scope`, `tampered-token`, `key-rotation`, `shutdown`, `no-token-in-log`. The script exits `0` only if all pass.

Note: Hydra puts scopes in the `scp` claim (array) by default; the script reads them from `scp`, so `STRATEGIES_JWT_SCOPE_CLAIM` is no longer needed. HTTPS is not covered (Hydra in `--dev` serves `http`).