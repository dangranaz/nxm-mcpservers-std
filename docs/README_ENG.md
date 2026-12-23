# nxm-mcpservers-std — Documentation

Italian version: [README_ITA.md](README_ITA.md)

Roadmap: [ROADMAP_ENG.md](ROADMAP_ENG.md)

Installation: [install/HOW_TO_INSTALL_ENG.md](install/HOW_TO_INSTALL_ENG.md) · Configuration: [config/CONFIGURATION_ENG.md](config/CONFIGURATION_ENG.md)

## Configuration

- The server keeps its configuration in the user's home directory:
  `~/.nxm/config/<product_name>.toml`, i.e. `~/.nxm/config/nxm-mcpservers-std.toml`.
- If the directory `~/.nxm/config/` is missing, the server creates it.
- If the file is missing, the server creates it with the default values.
- Example file: [config/config.example.toml](config/config.example.toml).
- The configuration is reloaded on request (`reload`); an invalid file is rejected and the last valid configuration stays in effect.
- Changes to the file are picked up automatically: the configuration directory is watched and, after 200 ms of quiet, the file is reloaded. An invalid or deleted file keeps the last valid configuration; the file is never recreated.

## `[auth]` — Authorization Server configuration

The `[auth]` section describes the Authorization Server from which the MCP server accepts OAuth 2.1 tokens. With security on (default), `--transport http` does not start unless `[auth]` is complete, that is with `issuer`, `audience` and `jwks_url` all set; stdio does not use OAuth.

- `issuer` — Issuer URL of the Authorization Server (RFC 8414). Must be `https://`, or `http://` on loopback only.
- `audience` — Audience (resource URL) this server accepts tokens for. Must be `https://`, or `http://` on loopback only.
- `jwks_url` — JWKS URL for fetching signing keys. Must be `https://`, or `http://` on loopback only.
- `required_scopes` — List of required scopes (max 32). Each scope must be non-empty, contain only RFC 6749 §3.3 characters (`%x21 / %x23-5B / %x5D-7E`), and have no duplicates.

Strings are stored as written; `url::Url::parse` is used only for validation. If any of `issuer`/`audience`/`jwks_url` is present, all three must be present. `required_scopes` requires `[auth]` to be configured.

When `[auth]` is configured (`issuer`, `audience` and `jwks_url` all set), `http.bind` may be a non-loopback address; otherwise only a loopback address is accepted.

- The tool's working directory is set in the configuration file (`[workspace] dir`).
- `workspace.dir` accepts one of: `~`, `~/<path>`, or an absolute path (`/…`).
- `.nxmignore` MUST be present in that working directory.
- Generic tool (this product): `~/.nxm/ignore/nxm-mcpservers-std/.nxmignore`.
- Specific tools: their own working directory, with their specific content.
- If the directory or the file is missing, the server creates them.
- An existing working directory or `.nxmignore` is never modified.

The `.nxmignore` file is created with the following content:

```
# .nxmignore for nxm-mcpservers-std
# One path pattern per line. Lines starting with # are comments.
# Exclusion only: this file is not a security boundary.
```

## Logs

Logs are written only to files, never to stdout/stderr. Each event is a single
human-readable line:

```
2026-12-09T11:11:00.941024Z  INFO probe::mod: hello world key="value" n=3
```

- Valid levels: `error`, `warn`, `info`, `debug`, `trace`.
- Runtime level changes via `set_level()`.
- Directory permissions `0o700`, file permissions `0o600`.
- Existing files are appended (never truncated).
- A symlinked log directory or file is rejected; the file name must be a plain name (no `/`, no `..`).
- Global subscriber installation via `install_global()`; a second call fails
  with `LogError::AlreadyInstalled`.
- Logs are rotated by size: when writing a line would exceed `max_file_bytes`
  (default 10 MiB), the file is rotated to `<name>.1` … `<name>.N` (default
  `N = 5`), keeping at most `max_files` rotated files; a line longer than
  `max_file_bytes` is written whole.
- Sensitive values are redacted before writing: `authorization`, `token`,
  `access_token`, `refresh_token`, `id_token`, `password`, `passwd`, `secret`,
  `client_secret`, `api_key`, `apikey`, `cookie` and `set_cookie` keys
  (case-insensitive), `Bearer <token>` and JWT-shaped strings are replaced
  with `[REDACTED]`; control characters are escaped so one event is always one
  line.
- Log directory of this product: `~/.nxm/logs/nxm-mcpservers-std/` (created `0700` if missing).
