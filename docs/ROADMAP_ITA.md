# nxm-mcpservers-std — Roadmap

Versione inglese: [ROADMAP_ENG.md](ROADMAP_ENG.md)

Ultimo aggiornamento: 2026-12-22. Stati: `completed`, `in progress`, `planned`, `under consideration`.

## Obiettivi e stadio attuale

`nxm-mcpservers-std` è il server MCP generico e standard della piattaforma NXM. L'obiettivo è una
base sicura, osservabile e configurabile che i server MCP NXM specifici possano riusare.

Stadio attuale: **fondamenta complete, sviluppo iniziale** (tutti i crate sotto la 1.0).
Configurazione, log, autorizzazione OAuth 2.1 ed entrambi i trasporti (stdio, Streamable HTTP)
sono implementati e testati. L'unico tool è `echo`, simulato; non esistono ancora tool di prodotto.

| Crate | Versione | Stato |
|-------|----------|-------|
| `nxm_config` | 0.8.0 | completed per lo scopo attuale |
| `nxm_logs` | 0.3.1 | completed per lo scopo attuale |
| `nxm_auth` | 0.6.0 | completed per lo scopo attuale |
| `nxm_server` | 0.11.0 | completed per lo scopo attuale |

## Tappe completate

| Data | Tappa | Stato | Riferimento |
|------|-------|-------|-------------|
| 2026-12-07 | Scaffold del workspace Cargo, profili e lint standard | completed | `0.1.0` di ogni crate |
| 2026-12-08 | Schema di configurazione tipizzato, parsing TOML, validazione; crate rinominati `nxm_*`; regole di ingegneria adottate | completed | `nxm_config` da 0.2.0 a 0.4.0 |
| 2026-12-09 | File di configurazione creato dai default, creazione di directory di lavoro e `.nxmignore` | completed | `nxm_config` 0.5.0 |
| 2026-12-09 | Log solo su file con livello a runtime | completed | `nxm_logs` 0.2.0 |
| 2026-12-09 | Server MCP su stdio con il tool simulato `echo` | completed | `nxm_server` 0.2.0 |
| 2026-12-10 | Rotazione dei log per dimensione con retention, segreti oscurati; `ConfigStore` con ricarica | completed | `nxm_logs` 0.3.0, `nxm_config` 0.6.0 |
| 2026-12-11 | Osservatore del file di configurazione, `logging.level` a caldo, ambiente preparato all'avvio | completed | `nxm_server` da 0.4.0 a 0.5.0, `nxm_logs` 0.3.1 |
| 2026-12-12 | Trasporto Streamable HTTP su `POST /mcp` | completed | `nxm_server` 0.6.0 |
| 2026-12-13 | Arresto pulito, timeout di richiesta, header di sicurezza | completed | `nxm_server` da 0.7.0 a 0.8.0 |
| 2026-12-14 | Accept loop proprio con timeout di lettura degli header e limite di connessioni | completed | `nxm_server` 0.9.0, `nxm_config` 0.7.0 |
| 2026-12-15 | Sezione di configurazione `[auth]` (issuer, audience, URL JWKS, scope richiesti) | completed | `nxm_config` 0.8.0 |
| 2026-12-17 | Validazione JWT su JWKS, download del JWKS solo dall'URL configurato | completed | `nxm_auth` da 0.2.0 a 0.4.0 |
| 2026-12-19 | Protected Resource Metadata (RFC 9728), sfide `WWW-Authenticate`, OAuth 2.1 su HTTP | completed | `nxm_auth` 0.5.0, `nxm_server` 0.10.0 |
| 2026-12-20 | Ricarica del JWKS su `kid` sconosciuto, scope da `scope` o `scp`, verifica end-to-end con Ory Hydra | completed | `nxm_auth` 0.6.0, `nxm_server` 0.11.0, `scripts/dev-hydra-e2e.sh` |
| 2026-12-22 | Documentazione allineata al codice, verificata da `docs_facts.rs` | completed | `crates/nxm_server/tests/docs_facts.rs` |
| 2026-12-22 | Script `scripts/build.sh`, `up.sh`, `down.sh`: binario release versionato in `build/`, avvio e arresto del server HTTP | completed | `scripts/` |

La storia di ogni crate è nel suo `CHANGELOG.md`.

## In corso

| Tappa | Stato | Note |
|-------|-------|------|
| Documentazione pubblica (README, roadmap, guide di installazione e configurazione) | in progress | README, roadmap, guide di installazione e di configurazione sono pronti; mancano i documenti di architettura e design |

## Pianificato

Nessuna funzionalità ha ancora una release target concordata. Le voci pianificate verranno
aggiunte qui una volta approvate, con scopo, priorità, dipendenze e release target.

## In valutazione

Sono proposte, non impegni.

| Proposta | Valore atteso | Dipendenza |
|----------|---------------|------------|
| Sostituire `echo` con tool di prodotto reali | Rende il server utile oltre la verifica dello stack | Definizione del primo tool di prodotto |
| Far rispettare `.nxmignore` ai tool | Oggi il file viene creato ma nessun tool lo legge | Primo tool che tocca file |
| Documenti di architettura e ADR (`docs/architecture/`, `docs/design/`) | Richiesti dalle regole di documentazione; spiegano le scelte fatte | Nessuna |
| Packaging delle release e politica di versioning dei binari | Installazione senza compilare dai sorgenti | Politica di release da definire |

## Vincoli e dipendenze

- HTTP richiede un Authorization Server OAuth 2.1 esterno che pubblichi un JWKS; verificato con Ory Hydra v26.2.0.
- Toolchain fissata: Rust 1.100.0, edition 2024. Le dipendenze sono bloccate a versioni esatte nel `Cargo.toml` del workspace.
- Basato su `rmcp` 3.13.0, che implementa la specifica MCP 2026-07-28.
- La documentazione vive nella directory `docs/` di questo repository.
