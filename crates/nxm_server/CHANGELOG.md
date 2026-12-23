# Changelog — nxm_server

## 0.11.0 - 2026-12-20

- feat(server): rotate the JWKS on an unknown `kid` via `RefreshingValidator`, re-downloading at most once per 60 s without a restart

## 0.10.0 - 2026-12-19

- feat(server): OAuth 2.1 on the HTTP transport: with security on, `--transport http` refuses to start unless `[auth]` is complete and its JWKS downloads with a usable key; `/mcp` requires a valid bearer token (401/400/403 with `WWW-Authenticate`), and the Protected Resource Metadata (RFC 9728) is served publicly

## 0.9.0 - 2026-12-14

- feat(server): log warning at startup when `nxm_sec = false` (development only)

## 0.8.0 - 2026-12-13

- feat(server): own HTTP accept loop on hyper with header read timeout (5 s) and a limit of 64 simultaneous connections
## 0.7.0 - 2026-12-13

- feat(server): HTTP request timeout (10 s) and security headers (X-Content-Type-Options: nosniff, Cache-Control: no-store) on all HTTP responses

## 0.6.0 - 2026-12-12

- feat(server): graceful shutdown on SIGTERM/SIGINT for stdio and HTTP transports

## 0.5.0 - 2026-12-11

- feat(server): Streamable HTTP transport (`--transport http`) on POST /mcp with Origin/Host/body-size defences

## 0.4.0 - 2026-12-11

- feat(server): apply valid `logging.level` changes from the configuration file at runtime, without restart

## 0.3.0 - 2026-12-10

- feat(server): prepare logs, configuration and working directory before serving stdio

## 0.2.0 - 2026-12-09

- feat(server): MCP server over stdio with the simulated echo tool

## 0.1.0 - 2026-12-07

- feat: scaffold cargo workspace with standard profiles and lints
