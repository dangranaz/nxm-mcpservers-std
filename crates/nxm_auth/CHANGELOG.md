# Changelog — nxm_auth


## 0.6.0 - 2026-12-20

- feat(auth): read scopes from `scope` (RFC 9068) and, when absent, from `scp` (Hydra/Okta/Azure AD); `scope` takes precedence
## 0.5.0 - 2026-12-20

- feat(auth): add `RefreshingValidator` that re-downloads the JWKS on an unknown `kid` (at most once per `JWKS_REFRESH_MIN_INTERVAL`, 60 s), keeping the current keys when the refresh fails

## 0.4.0 - 2026-12-17

- feat(auth): add ResourceServer with Protected Resource Metadata (RFC 9728), WWW-Authenticate challenges (RFC 6750), and bearer_token parsing

## 0.3.0 - 2026-12-17

- feat(auth): add JWKS fetching from configured URL (JwksFetcher, FetchError, JWKS_MAX_BYTES, JWKS_TIMEOUT, JWKS_CONNECT_TIMEOUT)

## 0.2.0 - 2026-12-15

- feat(auth): add JWT token validation with JWKS in memory (RS256/ES256, iss/aud/exp/nbf/scope)

## 0.1.0 - 2026-12-07

- feat: scaffold cargo workspace with standard profiles and lints
