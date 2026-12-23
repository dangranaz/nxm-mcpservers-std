# Changelog — nxm_config

## 0.8.0 - 2026-12-15

- feat(config): add `[auth]` section with `issuer`, `audience`, `jwks_url`, `required_scopes`; URL validation (https only, or http on loopback); scope limits; non-loopback `http.bind` requires `nxm_sec = true` and configured `[auth]`

## 0.7.0 - 2026-12-14

- feat(config): add `nxm_sec` development flag (default `true`) to disable OAuth validation in debug builds with loopback bind; `[auth] enabled` removed from schema

## 0.6.0 - 2026-12-10

- feat(config): watch the config file and reload on change

## 0.5.0 - 2026-12-09

- feat(config): `load` reads and validates the existing config file without creating it; `ConfigStore` trait + `FileConfigStore` with `reload` (`ReloadOutcome::Unchanged`/`Changed`) and one notification per subscriber on change; an invalid file on reload keeps the last valid configuration


## 0.4.0 - 2026-12-08

- feat(config): working-directory expansion (`workspace.dir` = `~`, `~/…`, absolute), `.nxmignore` creation with `NXMIGNORE_HEADER`, symlink rejection for workspace dir and `.nxmignore`, `ConfigError::NotAFile` variant
## 0.3.0 - 2026-12-08

- feat(config): load or create configuration file from home directory (~/.nxm/config/nxm-mcpservers-std.toml) with secure permissions, size limit, symlink rejection, and validation

## 0.2.0 - 2026-12-08

- feat(config): typed configuration schema with defaults, TOML parse/serialize, and validation

## 0.1.0 - 2026-12-07

- feat: scaffold cargo workspace with standard profiles and lints
