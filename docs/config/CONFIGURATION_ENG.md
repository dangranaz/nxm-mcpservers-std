# nxm-mcpservers-std — Configuration

Italian version: [CONFIGURATION_ITA.md](CONFIGURATION_ITA.md)

Complete reference for the configuration file, the working directory with `.nxmignore`, and the logs.
A ready-to-use example is [config.example.toml](config.example.toml); the example equals the defaults
and is checked by a test (`crates/nxm_config/tests/example.rs`). Installation is in
[HOW_TO_INSTALL_ENG.md](../install/HOW_TO_INSTALL_ENG.md).

## 1. Locations and precedence

Four directories are involved. Do not confuse them:

| Role | Path | Created by |
|------|------|------------|
| Installation directory | the cloned repository; the binary is in `build/` | you (`git clone`, `scripts/build.sh`) |
| User configuration directory | `~/.nxm/config/` | the server, mode `0700` |
| Product working directory | `~/.nxm/ignore/nxm-mcpservers-std/` (`[workspace] dir`) | the server, mode `0700` |
| Log directory | `~/.nxm/logs/nxm-mcpservers-std/` | the server, mode `0700` |

There is no system-wide configuration directory.

- **File:** `~/.nxm/config/nxm-mcpservers-std.toml`, TOML. `~` is the home directory taken from `$HOME`.
- **Precedence:** there is one source only. The server reads the file; if it is missing it creates it with the defaults.
  There are no environment variables and no command-line options that override a value. The only command-line option
  is `--transport stdio|http`, which is not a configuration value.
- **Non-default location:** run the server with another `HOME`. The whole tree (`.nxm/config`, `.nxm/ignore`, `.nxm/logs`)
  then lives under that directory:

  ```bash
  HOME=/srv/nxm-sandbox build/nxm_server --transport http
  ```

- **Ownership and permissions:** the file belongs to the user that runs the server. The server rejects a configuration
  directory or file that is group- or world-writable, a file larger than 64 KiB, and a symbolic link in place of the file.
  Use mode `0700` for the directory and `0600` for the file.
- **Secrets:** the configuration holds none. The `[auth]` section contains public URLs; access tokens come from your Authorization
  Server and travel only in the `Authorization` header of requests. Do not put credentials in URLs: a URL with a user name,
  password or fragment is rejected.
- **Unknown keys** are rejected, so a misspelled key stops the server instead of being ignored.

## 2. Reload behaviour

The configuration directory is watched. After 200 ms without further changes the file is read again.

- A valid change to `logging.level` is applied immediately, without a restart.
- A change to any other key is read but takes effect only after a restart (`scripts/down.sh`, `scripts/up.sh`).
- An invalid, oversized or deleted file keeps the last valid configuration and logs `WARN nxm_config::watch`. The file is never recreated while the server runs.

## 3. Option reference

Required: none for stdio. For HTTP, `[auth]` (`issuer`, `audience`, `jwks_url`) is required.

| Key | Type | Default | Accepted values and constraints |
|-----|------|---------|---------------------------------|
| `server.name` | string | `"nxm-mcpservers-std"` | not empty; the name reported to MCP clients |
| `workspace.dir` | string | `"~/.nxm/ignore/nxm-mcpservers-std"` | `~`, `~/<path>` or an absolute path; no `..` component; not empty |
| `http.bind` | string | `"127.0.0.1:8080"` | numeric `ip:port` (IPv4, or IPv6 as `[::1]:8080`); `localhost` is not accepted; a non-loopback address needs a complete `[auth]` |
| `logging.level` | string | `"info"` | `error`, `warn`, `info`, `debug`, `trace` (lowercase) |
| `auth.issuer` | string | not set | URL of the Authorization Server (RFC 8414); `https://`, or `http://` on loopback only; no user, password, fragment or query |
| `auth.audience` | string | not set | resource URL the tokens are issued for; `https://`, or `http://` on loopback only; no user, password or fragment |
| `auth.jwks_url` | string | not set | URL of the signing keys (JWKS); `https://`, or `http://` on loopback only; no user, password or fragment |
| `auth.required_scopes` | list of strings | empty | up to 32 scopes; each not empty, only characters allowed by RFC 6749 §3.3, no duplicates; needs `issuer`, `audience` and `jwks_url` |

Interactions to remember:

- `issuer`, `audience` and `jwks_url` are all set or all absent. A partial `[auth]` is rejected.
- With HTTP and security on (the default), the server downloads the JWKS before it binds. It does not start (exit code 1) if `[auth]` is
  incomplete, the JWKS cannot be downloaded, or it holds no usable key (RSA with RS256, or EC P-256 with ES256).
- stdio ignores `[auth]` completely.
- The audience path decides the metadata route: for `audience = "https://mcp.example.com/mcp"` it is
  `/.well-known/oauth-protected-resource/mcp`.
- Known limit: the HTTP transport accepts `Host` values `localhost`, `127.0.0.1` and `::1` only. A non-loopback bind
  reached through a public host name answers `403`. Deriving the allowed hosts from `audience` is not implemented yet
  (see the [roadmap](../ROADMAP_ENG.md)).
- `workspace.dir` is expanded when the server starts; an existing directory and an existing `.nxmignore` are never modified.

## 4. Common scenarios

Local use over stdio: no change, the defaults are enough.

HTTP on loopback, against an Authorization Server on the same machine:

```toml
[http]
bind = "127.0.0.1:8080"

[auth]
issuer = "http://127.0.0.1:4444"
audience = "http://127.0.0.1:8080/mcp"
jwks_url = "http://127.0.0.1:4444/.well-known/jwks.json"
required_scopes = ["mcp:tools"]
```

HTTP behind HTTPS (production style):

```toml
[http]
bind = "0.0.0.0:8080"          # non-loopback: [auth] must be complete

[auth]
issuer = "https://as.example.com"
audience = "https://mcp.example.com/mcp"
jwks_url = "https://as.example.com/.well-known/jwks.json"
required_scopes = ["mcp:tools"]
```

Working directory of a specific tool, and more detailed logs:

```toml
[workspace]
dir = "~/.nxm/ignore/my-tool"

[logging]
level = "debug"
```

## 5. Default prompt for a coding agent

Copy this prompt to a coding agent to create the configuration for you.

```text
You are configuring the nxm-mcpservers-std MCP server on this machine.

1. Inspect first. Read docs/config/CONFIGURATION_ENG.md and docs/config/config.example.toml in the repository.
   Check whether ~/.nxm/config/nxm-mcpservers-std.toml, ~/.nxm/ignore/nxm-mcpservers-std/ and
   ~/.nxm/logs/nxm-mcpservers-std/ already exist, and read any existing configuration.
2. Do not overwrite anything that exists. If the configuration file already exists, show me the
   differences you propose and ask before changing it.
3. If it does not exist, create ~/.nxm/config/nxm-mcpservers-std.toml (directory mode 0700, file mode
   0600) from docs/config/config.example.toml. Keep the defaults unless I tell you otherwise. For
   the [auth] section use only values I give you. If I have not given them, leave [auth] commented out and tell
   me that the HTTP transport will not start without it. Never invent issuers, URLs, tokens or credentials.
4. Create the working directory named in [workspace] dir (default ~/.nxm/ignore/nxm-mcpservers-std/, mode
   0700) and, in it, the file .nxmignore (mode 0600) with exactly this content:
     # .nxmignore for nxm-mcpservers-std
     # One path pattern per line. Lines starting with # are comments.
     # Exclusion only: this file is not a security boundary.
5. Create the log directory ~/.nxm/logs/nxm-mcpservers-std/ with mode 0700 if it is missing. Do not use sudo
   or change permissions of anything outside ~/.nxm/.
6. Validate: run `cargo test -p nxm_config --test example` in the repository, then start the server for a
   moment (`HOME=<a temporary directory> build/nxm_server --transport stdio < /dev/null`) or, for the real
   home, check the last lines of ~/.nxm/logs/nxm-mcpservers-std/nxm-mcpservers-std.log for errors.
7. Report every file and directory you created or changed, with its mode, and anything you left for me to decide.
```

## 6. The `.nxmignore` file

- **Purpose:** an exclusion list that lives in the product working directory (`[workspace] dir`). It is meant to tell the
  NXM tools which paths of that directory to skip.
- **Who reads it today:** no tool does yet. The server creates the file and never modifies it. The only tool, `echo`, does not touch files.
  The file is ready for the tools that will work with the directory (see the [roadmap](../ROADMAP_ENG.md)).
- **Where:** at the root of the working directory, `~/.nxm/ignore/nxm-mcpservers-std/.nxmignore` by default. The directory is the
  value of `workspace.dir`, expanded at startup. Specific tools use their own directory and their own file.
- **Created content:** three comment lines (see the prompt above). Mode `0600`; the directory is `0700`.
- **Syntax:** one path pattern per line; a line that starts with `#` is a comment. The server has no matching engine, so the
  matching rules, precedence and negation are defined by the tool that reads the file. Do not assume `.gitignore` semantics.
- **Relationship with `.gitignore`:** none. Git does not read `.nxmignore`, and `.nxmignore` does not read `.gitignore`.
- **Committed or local:** local. It lives under your home directory, outside any repository, and is created automatically.
- **Security:** it excludes paths; it is not a security boundary. Do not rely on it to hide secrets.

## 7. Logs

- **Directory:** `~/.nxm/logs/nxm-mcpservers-std/`, mode `0700`. **File:** `nxm-mcpservers-std.log`, mode `0600`. The path is under the home directory
  (`$HOME`); the only way to move it is to run with another `HOME`.
- **Destination:** files only. The server never writes logs to stdout or stderr, so stdio stays clean for the protocol.
- **Format:** one human-readable line per event:

  ```text
  2026-12-22T16:12:45.648762Z  INFO nxm_server::http: listening addr=127.0.0.1:18081
  ```

- **Levels:** `error`, `warn`, `info`, `debug`, `trace`, set by `logging.level`. Until the configuration is read the level is `info`.
  A change is applied live. At `trace`, libraries outside this project may write network addresses.
- **Rotation and retention:** by size. A file that would exceed 10 MiB is renamed to `<name>.1`, older ones shift up to `<name>.5`; the oldest is
  deleted. Both values are fixed in code (`DEFAULT_MAX_FILE_BYTES`, `DEFAULT_MAX_FILES`), not configurable.
- **Safety:** a symbolic link in place of the log directory or file is rejected; existing files are appended, never truncated.
- **Which log to read:**

  | Failure | Look for |
  |---------|----------|
  | startup, configuration | `ERROR … startup failed error=<cause chain>`, `invalid configuration: <key>`, `insecure file permissions` |
  | configuration reload | `WARN nxm_config::watch`, `configuration reloaded` |
  | OAuth and JWKS | `nxm_auth::jwks` lines (`JWKS refreshed`), `401`/`403` outcomes |
  | runtime | `nxm_server::http` and `nxm_server::startup` lines |

- **Sensitive data:** bearer tokens, JWT-shaped strings and values of keys such as `authorization`, `token`, `password`,
  `secret`, `client_secret`, `api_key`, `cookie` are replaced with `[REDACTED]`; control characters are escaped, so one event is always one line.
- **Sharing a log:** send only the last relevant lines, after reading them. Remove host names and addresses you consider private.
