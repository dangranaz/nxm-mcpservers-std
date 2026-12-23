# nxm-mcpservers-std — Documentazione

Versione inglese: [README_ENG.md](README_ENG.md)

Roadmap: [ROADMAP_ITA.md](ROADMAP_ITA.md)

Installazione: [install/HOW_TO_INSTALL_ITA.md](install/HOW_TO_INSTALL_ITA.md) · Configurazione: [config/CONFIGURATION_ITA.md](config/CONFIGURATION_ITA.md)

## Configurazione

- Il server tiene la configurazione nella home dell'utente:
  `~/.nxm/config/<nome_prodotto>.toml`, cioè `~/.nxm/config/nxm-mcpservers-std.toml`.
- Se la directory `~/.nxm/config/` non esiste, il server la crea.
- Se il file non esiste, il server lo crea con i valori di default.
- File di esempio: [config/config.example.toml](config/config.example.toml).
- La configurazione viene riletta su richiesta (`reload`); un file non valido viene rifiutato e resta in vigore l'ultima configurazione valida.
- Le modifiche al file vengono rilette automaticamente: la directory di configurazione è osservata e, dopo 200 ms di quiete, il file viene ricaricato. Un file non valido o cancellato lascia in vigore l'ultima configurazione valida; il file non viene mai ricreato.

## `[auth]` — Configurazione del server di autorizzazione

La sezione `[auth]` descrive il server di autorizzazione da cui il server MCP accetta token OAuth 2.1. Con la sicurezza attiva (default), `--transport http` non parte se `[auth]` non è completa, cioè se manca uno fra `issuer`, `audience` e `jwks_url`; stdio non usa OAuth.

- `issuer` — URL dell'emittente del server di autorizzazione (RFC 8414). Deve essere `https://`, oppure `http://` solo su loopback.
- `audience` — Audience (URL della risorsa) di cui questo server accetta i token. Deve essere `https://`, oppure `http://` solo su loopback.
- `jwks_url` — URL JWKS per il recupero delle chiavi di firma. Deve essere `https://`, oppure `http://` solo su loopback.
- `required_scopes` — Lista degli scope richiesti (max 32). Ogni scope deve essere non vuoto, contenere solo caratteri RFC 6749 §3.3 (`%x21 / %x23-5B / %x5D-7E`), e non avere duplicati.

Le stringhe sono conservate come scritte; `url::Url::parse` è usato solo per la validazione. Se è presente uno qualsiasi fra `issuer`/`audience`/`jwks_url`, devono esserli tutti e tre. `required_scopes` richiede che `[auth]` sia configurata.

Quando `[auth]` è configurata (`issuer`, `audience` e `jwks_url` presenti), `http.bind` può essere un indirizzo non loopback; altrimenti è accettato solo un indirizzo loopback.

- La directory di lavoro del tool è indicata nel file di configurazione (`[workspace] dir`).
- `workspace.dir` accetta uno dei seguenti valori: `~`, `~/<percorso>` o un percorso assoluto (`/…`).
- `.nxmignore` DEVE essere presente in quella directory di lavoro.
- Tool generico (questo prodotto): `~/.nxm/ignore/nxm-mcpservers-std/.nxmignore`.
- Tool specifici: la propria directory di lavoro, con il contenuto specifico.
- Se la directory o il file mancano, il server li crea.
- Una directory di lavoro o un `.nxmignore` esistenti non vengono mai modificati.

Il file `.nxmignore` viene creato con il seguente contenuto:

```
# .nxmignore for nxm-mcpservers-std
# One path pattern per line. Lines starting with # are comments.
# Exclusion only: this file is not a security boundary.
```

## Log

I log sono scritti solo su file, mai su stdout/stderr. Ogni evento è una singola
riga leggibile:

```
2026-12-09T11:11:00.941024Z  INFO probe::mod: hello world key="value" n=3
```

- Livelli validi: `error`, `warn`, `info`, `debug`, `trace`.
- Cambio del livello a runtime tramite `set_level()`.
- Permessi directory `0o700`, permessi file `0o600`.
- I file esistenti vengono aggiunti (mai troncati).
- Una directory o un file di log che sono symlink vengono rifiutati; il nome del file deve essere semplice (niente `/`, niente `..`).
- Installazione del subscriber globale tramite `install_global()`; una seconda
  chiamata fallisce con `LogError::AlreadyInstalled`.
- I log vengono ruotati per dimensione: quando la scrittura di una riga supererebbe `max_file_bytes`
  (default 10 MiB), il file viene ruotato in `<nome>.1` … `<nome>.N` (default
  `N = 5`), mantenendo al più `max_files` file ruotati; una riga più lunga di
  `max_file_bytes` viene scritta intera.
- I valori sensibili vengono oscurati prima della scrittura: le chiavi
  `authorization`, `token`, `access_token`, `refresh_token`, `id_token`,
  `password`, `passwd`, `secret`, `client_secret`, `api_key`, `apikey`,
  `cookie` e `set_cookie` (senza distinzione maiuscole/minuscole), i valori
  `Bearer <token>` e le stringhe in formato JWT sono sostituiti con
  `[REDACTED]`; i caratteri di controllo sono neutralizzati con escape, così
  un evento resta sempre una sola riga.
- Directory dei log di questo prodotto: `~/.nxm/logs/nxm-mcpservers-std/` (creata `0700` se manca).
