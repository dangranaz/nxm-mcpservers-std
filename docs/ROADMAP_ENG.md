# nxm-mcpservers-std — Roadmap

Italian version: [ROADMAP_ITA.md](ROADMAP_ITA.md)

Last updated: 2026-12-22. Statuses: `completed`, `in progress`, `planned`, `under consideration`.

## Goals and current stage

`nxm-mcpservers-std` is the generic, standard MCP server of the NXM platform. The goal is a
secure, observable and configurable base that specific NXM MCP servers can reuse.

Current stage: **foundation complete, early development** (all crates below 1.0). Configuration,
logging, OAuth 2.1 authorization and both transports (stdio, Streamable HTTP) are implemented and
tested. The only tool is the simulated `echo`; no product tools exist yet.

| Crate | Version | Status |
|-------|---------|--------|
| `nxm_config` | 0.8.0 | completed for the current scope |
| `nxm_logs` | 0.3.1 | completed for the current scope |
| `nxm_auth` | 0.6.0 | completed for the current scope |
| `nxm_server` | 0.11.0 | completed for the current scope |

## Completed milestones

| Date | Milestone | Status | Reference |
|------|-----------|--------|-----------|
| 2026-12-07 | Cargo workspace scaffold, standard profiles and lints | completed | `0.1.0` of every crate |
| 2026-12-08 | Typed configuration schema, TOML parsing, validation; crates renamed to `nxm_*`; engineering rules adopted | completed | `nxm_config` 0.2.0 to 0.4.0 |
| 2026-12-09 | Configuration file created from defaults, working directory and `.nxmignore` creation | completed | `nxm_config` 0.5.0 |
| 2026-12-09 | Write-only file logging with runtime level | completed | `nxm_logs` 0.2.0 |
| 2026-12-09 | MCP server over stdio with the simulated `echo` tool | completed | `nxm_server` 0.2.0 |
| 2026-12-10 | Size-based log rotation with retention, redaction of secrets; `ConfigStore` with reload | completed | `nxm_logs` 0.3.0, `nxm_config` 0.6.0 |
| 2026-12-11 | Config file watcher, live `logging.level`, environment prepared at startup | completed | `nxm_server` 0.4.0 to 0.5.0, `nxm_logs` 0.3.1 |
| 2026-12-12 | Streamable HTTP transport on `POST /mcp` | completed | `nxm_server` 0.6.0 |
| 2026-12-13 | Graceful shutdown, request timeout, security headers | completed | `nxm_server` 0.7.0 to 0.8.0 |
| 2026-12-14 | Own accept loop with header read timeout and connection limit | completed | `nxm_server` 0.9.0, `nxm_config` 0.7.0 |
| 2026-12-15 | `[auth]` configuration section (issuer, audience, JWKS URL, required scopes) | completed | `nxm_config` 0.8.0 |
| 2026-12-17 | JWT validation against a JWKS, JWKS download from the configured URL only | completed | `nxm_auth` 0.2.0 to 0.4.0 |
| 2026-12-19 | Protected Resource Metadata (RFC 9728), `WWW-Authenticate` challenges, OAuth 2.1 on HTTP | completed | `nxm_auth` 0.5.0, `nxm_server` 0.10.0 |
| 2026-12-20 | JWKS refresh on unknown `kid`, scopes from `scope` or `scp`, end-to-end check against Ory Hydra | completed | `nxm_auth` 0.6.0, `nxm_server` 0.11.0, `scripts/dev-hydra-e2e.sh` |
| 2026-12-22 | Documentation aligned with the code, checked by `docs_facts.rs` | completed | `crates/nxm_server/tests/docs_facts.rs` |
| 2026-12-22 | Scripts `scripts/build.sh`, `up.sh`, `down.sh`: versioned release binary in `build/`, HTTP server start and stop | completed | `scripts/` |

The per-crate history is in each crate's `CHANGELOG.md`.

## In progress

| Milestone | Status | Notes |
|-----------|--------|-------|
| Public-facing documentation set (README, roadmap, installation and configuration guides) | in progress | README, roadmap, installation and configuration guides are done; architecture and design documents are still missing |

## Planned

No feature has an agreed target release yet. Planned items will be added here once approved,
with purpose, priority, dependencies and target release.

## Under consideration

These are proposals, not commitments.

| Proposal | Expected value | Dependency |
|----------|----------------|------------|
| Replace `echo` with real product tools | Makes the server useful beyond the stack check | Definition of the first product tool |
| Make tools honor `.nxmignore` | The file is created today but no tool reads it yet | First tool that touches files |
| Architecture documents and ADRs (`docs/architecture/`, `docs/design/`) | Required by the documentation rules; explains the choices made | None |
| Release packaging and versioning policy for binaries | Installation without building from source | Release policy to be defined |

## Constraints and dependencies

- HTTP requires an external OAuth 2.1 Authorization Server that publishes a JWKS; checked against Ory Hydra v26.2.0.
- Pinned toolchain: Rust 1.100.0, edition 2024. Dependencies are pinned to exact versions in the workspace `Cargo.toml`.
- Built on `rmcp` 3.13.0, which implements MCP spec 2026-07-28.
- Documentation lives in the `docs/` directory of this repository.
