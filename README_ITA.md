<div align="center">

# nxm-mcpservers-std

[![License](https://img.shields.io/badge/license-PolyForm%20Noncommercial-blue.svg)](LICENSE.md)
[![Rust](https://img.shields.io/badge/Rust-1.100.0-000000?logo=rust&logoColor=white)](https://www.rust-lang.org)
[![MCP](https://img.shields.io/badge/MCP-stdio%20%2B%20Streamable%20HTTP-5A4FCF)](docs/README_ITA.md)
[![Auth](https://img.shields.io/badge/OAuth-2.1-2E7D32)](docs/README_ITA.md)
[![Version](https://img.shields.io/badge/nxm__server-0.11.0-blue)](crates/nxm_server/CHANGELOG.md)

**Server MCP standard in Rust, sicuro per default — parte della piattaforma NXM**

Versione inglese: [README_ENG.md](README_ENG.md)

<br>

<picture>
  <source srcset="docs/assets/banner-nexum-ai.webp" type="image/webp">
  <img src="docs/assets/banner-nexum-ai.png" alt="Banner Nexum-AI" width="1000" height="553">
</picture>

<br>

`nxm-mcpservers-std` è un server Model Context Protocol (MCP) scritto in Rust. Parla con i
client MCP via stdio o Streamable HTTP, protegge il trasporto HTTP con OAuth 2.1 e segue le
convenzioni NXM per configurazione, directory di lavoro, `.nxmignore` e log.

- **Repo:** workspace Cargo con quattro crate versionati in modo indipendente
- **Protocollo:** MCP 2026-07-28 (`server/discover`); sono serviti anche i client vecchi che usano `initialize`
- **Trasporti:** stdio e Streamable HTTP su `POST /mcp`
- **Autorizzazione:** resource server OAuth 2.1 (token JWT, JWKS, metadati RFC 9728), attivo per default
- **Configurazione:** `~/.nxm/config/nxm-mcpservers-std.toml`, creato con i default se manca, ricaricato a caldo
- **Log:** `~/.nxm/logs/nxm-mcpservers-std/`, solo su file, rotazione per dimensione, segreti oscurati
- **Stato attuale:** fondamenta complete; un solo tool simulato (`echo`). Vedi la [roadmap](docs/ROADMAP_ITA.md)

</div>

## Scopo

`nxm-mcpservers-std` è il server MCP generico e standard della piattaforma NXM. Fornisce le
parti che servono a ogni server MCP NXM: una configurazione tipizzata, un livello di log sicuro,
la validazione dei token OAuth 2.1 e un guscio server stdio/HTTP rinforzato. I tool specifici
mantengono la propria directory di lavoro e il proprio contenuto di `.nxmignore`.

## Stato

Sviluppo iniziale (versioni dei crate inferiori a 1.0). Le fondamenta sono implementate e
coperte da test: configurazione, log, autorizzazione ed entrambi i trasporti. Il server espone
per ora un solo tool simulato, `echo`, usato per esercitare l'intero stack. Dettagli e date
sono in [docs/ROADMAP_ITA.md](docs/ROADMAP_ITA.md).

## Punti principali

| Area | Cosa offre |
|------|------------|
| Trasporti | stdio (JSON-RPC su stdin/stdout) e Streamable HTTP senza sessioni |
| Autorizzazione | Token bearer OAuth 2.1, download del JWKS e rotazione delle chiavi, sfide `WWW-Authenticate` |
| Rinforzo | Allowlist `Origin`/`Host`, limite del corpo, timeout di richiesta e di header, limite di connessioni |
| Configurazione | TOML tipizzato, default creati al primo avvio, ricarica a caldo con debounce di 200 ms |
| Log | Log solo su file, cambio livello a runtime, rotazione, segreti oscurati |
| Ciclo di vita | Arresto pulito su SIGTERM e SIGINT, codice di uscita 0 |

## Crate

| Crate | Versione | Ruolo |
|-------|----------|-------|
| `nxm_config` | 0.8.0 | gestione della configurazione |
| `nxm_logs` | 0.3.1 | gestione dei log |
| `nxm_auth` | 0.6.0 | autorizzazione OAuth 2.1 |
| `nxm_server` | 0.11.0 | il server MCP |

## Avvio rapido

```bash
cargo build --release -p nxm_server
./target/release/nxm_server                    # stdio
./target/release/nxm_server --transport http   # Streamable HTTP (richiede [auth])
```

Al primo avvio il server crea configurazione, directory di lavoro, `.nxmignore` e directory
dei log sotto `~/.nxm/`. Passo per passo: [docs/install/HOW_TO_INSTALL_ITA.md](docs/install/HOW_TO_INSTALL_ITA.md).

## Scarica il binario

I binari precompilati sono pubblicati nella pagina Releases:
https://github.com/dangranaz/nxm-mcpservers-std/releases

```bash
gh release download --repo dangranaz/nxm-mcpservers-std --pattern 'nxm_server-*' --pattern SHA256SUMS
shasum -a 256 -c SHA256SUMS
chmod +x nxm_server-<version>-macos-arm64
./nxm_server-<version>-macos-arm64
```

Note:
- Solo macOS Apple Silicon (arm64).
- Il binario non è firmato né notarizzato: se il browser lo mette in quarantena, eseguire `xattr -d com.apple.quarantine <file>`.
## Configurazione (standard)

- Percorso: `~/.nxm/config/<nome_prodotto>.toml` → `~/.nxm/config/nxm-mcpservers-std.toml`.
- Se la directory non esiste viene creata; se il file non esiste viene creato con i valori di default.
- Esempio: [docs/config/config.example.toml](docs/config/config.example.toml). Riferimento completo, prompt per l'agente di coding, `.nxmignore` e log: [docs/config/CONFIGURATION_ITA.md](docs/config/CONFIGURATION_ITA.md).

## `.nxmignore` (standard)

- La directory di lavoro è indicata nel file di configurazione (`[workspace] dir`); `.nxmignore` sta lì.
- `workspace.dir` accetta uno dei seguenti valori: `~`, `~/<percorso>` o un percorso assoluto (`/…`).
- Per questo tool generico: `~/.nxm/ignore/nxm-mcpservers-std/.nxmignore`.
- I tool specifici usano la propria directory di lavoro con il proprio contenuto di `.nxmignore`.
- Se la directory o il file mancano, il server li crea.
- Una directory di lavoro o un `.nxmignore` esistenti non vengono mai modificati.

## Uso con stdio

Compila e avvia il server; un client MCP lo lancia e parla JSON-RPC su stdin/stdout:

```bash
cargo build --release -p nxm_server
./target/release/nxm_server
```

- Tool `echo`: restituisce `message` invariato. `message` deve avere da 1 a 1024 caratteri, senza
  caratteri di controllo tranne tab e a capo; altrimenti il tool risponde con un errore.
- Protocollo: MCP 2026-07-28 (`server/discover`); sono serviti anche i client vecchi che usano `initialize`.
- Su stdio, stdout contiene solo messaggi del protocollo; il server esce con codice 0 quando stdin si chiude.
- Il server gestisce SIGTERM e SIGINT per un arresto pulito (graceful shutdown) su entrambi i trasporti (stdio e HTTP), uscendo con codice 0 entro pochi secondi.
- All'avvio il server prepara l'ambiente prima di servire: apre (o crea) il file di log in
  `~/.nxm/logs/nxm-mcpservers-std/nxm-mcpservers-std.log` (modalità `0600`, directory `0700`),
  crea `~/.nxm/config/nxm-mcpservers-std.toml` e `~/.nxm/ignore/nxm-mcpservers-std/.nxmignore` se mancano,
  e applica `logging.level` dalla configurazione.
  Se la configurazione non è valida, l'errore viene registrato nel log e il processo esce con codice 1.
- Mentre il server gira, una modifica valida di `logging.level` nel file di configurazione viene
  applicata subito, senza riavvio; una modifica non valida viene registrata nel log
  (`WARN nxm_config::watch`) e il livello precedente resta attivo.

## Uso con HTTP

Compila e avvia il server con il trasporto HTTP; un client MCP parla JSON-RPC su `POST /mcp`:

```bash
cargo build --release -p nxm_server
./target/release/nxm_server --transport http
```

- Endpoint: `POST /mcp` all'indirizzo `http.bind` della configurazione (default `127.0.0.1:8080`).
- Trasporto: Streamable HTTP senza sessioni, risposte JSON.
- Difese: `Origin` e `Host` validati (allowlist), limite del corpo della richiesta (1 MiB), metodi HTTP consentiti (`POST` su `/mcp`).
- Sicurezza: ogni risposta include `X-Content-Type-Options: nosniff` e `Cache-Control: no-store`.
- Timeout: le richieste che non completano entro 10 secondi ricevono `408 Request Timeout` e la connessione viene chiusa.
- Limiti di connessione: al massimo 64 connessioni simultanee (`MAX_CONNECTIONS`); una connessione che non completa gli header entro 5 secondi (`HEADER_READ_TIMEOUT`) viene chiusa senza risposta.
- Autorizzazione OAuth 2.1 (attiva per default): il server parte solo se `[auth]` è completa (`issuer`, `audience`, `jwks_url`) e il JWKS si scarica con almeno una chiave usabile; altrimenti esce con codice 1 e scrive la causa nel log. `POST /mcp` richiede `Authorization: Bearer <token>` valido: senza token → `401`, header malformato → `400`, token non valido o scaduto → `401` `invalid_token`, scope insufficienti → `403` `insufficient_scope`, sempre con `WWW-Authenticate`.
- Gli scope del token si leggono dal claim `scope` (RFC 9068); se assente, dal claim `scp` (array o stringa separata da spazi, come Hydra e Okta).
- Metadati della risorsa (RFC 9728): `GET /.well-known/oauth-protected-resource<percorso di audience>`, senza token (per `audience = "https://mcp.example.com/mcp"`: `/.well-known/oauth-protected-resource/mcp`).
- Rotazione delle chiavi: un token con `kid` sconosciuto provoca al massimo un nuovo download del JWKS (almeno 60 secondi tra un download e l'altro; le richieste simultanee condividono lo stesso download); se il download fallisce restano in uso le chiavi correnti, senza riavvio.
- Su `--transport stdio` (o senza argomenti) resta il server stdio di oggi, senza OAuth.

## Sviluppo

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-targets
cargo test --doc --workspace
cargo audit
```

- Toolchain fissata in `rust-toolchain.toml` (Rust 1.100.0, edition 2024); il codice `unsafe` è vietato.
- `scripts/dev-hydra-e2e.sh` esegue controlli manuali end-to-end OAuth 2.1 contro Ory Hydra in Docker (non fa parte di `cargo test`).
- `scripts/build.sh` compila il binario release in `build/` con versione e link `nxm_server`.
- `scripts/up.sh` avvia il server HTTP in background (pid file in `build/`).
- `scripts/down.sh` ferma il server avviato con `up.sh`.
- `scripts/mirror.sh [--update]` copia il progetto in una destinazione pulita e crea un repository git con un solo commit; con `--update` sincronizza la copia esistente con un commit incrementale sopra la storia esistente (solo locale, nessun push).

## Documentazione

Vedi [docs/README_ITA.md](docs/README_ITA.md). Installazione: [docs/install/HOW_TO_INSTALL_ITA.md](docs/install/HOW_TO_INSTALL_ITA.md). Configurazione: [docs/config/CONFIGURATION_ITA.md](docs/config/CONFIGURATION_ITA.md). Stato e piani del progetto: [docs/ROADMAP_ITA.md](docs/ROADMAP_ITA.md).

## Licenza

PolyForm Noncommercial License 1.0.0 ([LICENSE.md](LICENSE.md)). Gratuita per uso non commerciale. L'uso commerciale richiede una licenza commerciale separata dal titolare del copyright. Testo completo: https://polyformproject.com/licenses/noncommercial/1.0.0.
