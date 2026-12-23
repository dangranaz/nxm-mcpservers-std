# Flag di sviluppo `nxm_sec`

> **Solo per sviluppo locale.** Questa funzionalità è documentata esclusivamente in `docs/dev/` e **non** compare nei README pubblici, nell'esempio di configurazione né nel file creato di default.

## Scopo

La chiave `nxm_sec` (default `true`) permette di disattivare la verifica OAuth 2.1 del trasporto HTTP per lavorare in locale senza un Authorization Server.

Con `nxm_sec = false` e `--transport http`: il JWKS non viene scaricato, `/mcp` risponde senza token e la rotta dei metadati (`/.well-known/oauth-protected-resource…`) non esiste (`404`). La sezione `[auth]`, se presente, viene ignorata. Con `nxm_sec = true` (default) invece il server HTTP **non parte** se `[auth]` è incompleta o il JWKS non si scarica.

## Regole di attivazione

`nxm_sec = false` è accettato **solo** se **entrambe** le condizioni sono vere:

1. **Build di sviluppo** (`debug_assertions` attivo, cioè `cargo build` o `cargo run` senza `--release`).
2. **Bind HTTP in loopback** (`http.bind` = `127.0.0.1:<porta>` o `[::1]:<porta>`; `localhost` non è accettato: serve un IP numerico).

In tutti gli altri casi la configurazione viene rifiutata all'avvio:

| `nxm_sec` | Build | `http.bind` | Risultato |
|-----------|-------|-------------|-----------|
| `false`   | dev   | loopback    | ✅ OK |
| `false`   | dev   | non-loopback | ❌ Errore su `nxm_sec` |
| `false`   | release | qualsiasi | ❌ Errore su `nxm_sec` |
| `true`    | qualsiasi | loopback | ✅ OK |
| `true`    | qualsiasi | non-loopback | ✅ OK se `[auth]` è configurata, altrimenti ❌ errore su `http.bind` |

## Esempio di configurazione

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
# Con nxm_sec = false questa sezione viene ignorata (niente JWKS, niente token)
```

## Comportamento all'avvio

Quando `nxm_sec = false` è attivo, il server scrive una riga di avviso nel log:

```
WARN nxm_server::startup: security disabled (nxm_sec=false), development only
```

Questa riga viene emessa **solo all'avvio**. Un cambio di `nxm_sec` nel file di configurazione a runtime **non** viene rilevato né applicato (il watcher ricarica solo `logging.level`).

## Note per gli sviluppatori

- Il flag disattiva **solo** la validazione OAuth. Tutti gli altri controlli di sicurezza (Origin/Host allowlist, limiti di body, timeout, header di sicurezza) restano sempre attivi.
- `nxm_sec` non viene serializzato nel file quando vale `true` (default), quindi il file creato da `load_or_create` non lo contiene.
- La sezione `[auth]` è ora vuota (`deny_unknown_fields`); `[auth]\nenabled = false` causa errore di parsing.

## Prova con un authorization server reale (Hydra)

Script manuale: `scripts/dev-hydra-e2e.sh`.

Prerequisiti: Docker attivo (`orb start`), `curl` e `python3`.

Comando: `./scripts/dev-hydra-e2e.sh`

Otto controlli (in quest'ordine): `metadata`, `no-token`, `valid-token`, `insufficient-scope`, `tampered-token`, `key-rotation`, `shutdown`, `no-token-in-log`. Lo script esce `0` solo se tutti passano.

Nota: Hydra mette gli scope nel claim `scp` (array) di default; lo script li legge anche da `scp`, quindi `STRATEGIES_JWT_SCOPE_CLAIM` non serve più. HTTPS non è coperto (Hydra in `--dev` serve `http`).