# nxm-mcpservers-std — Come installare

Versione inglese: [HOW_TO_INSTALL_ENG.md](HOW_TO_INSTALL_ENG.md)

Questa guida porta da una macchina pulita a un server avviato e verificato. Il prodotto si compila dai
sorgenti; non esiste ancora una distribuzione in pacchetti (vedi la [roadmap](../ROADMAP_ITA.md)).
La configurazione è descritta in [CONFIGURATION_ITA.md](../config/CONFIGURATION_ITA.md).

## 1. Piattaforme supportate e prerequisiti

| Voce | Requisito | Stato |
|------|-----------|-------|
| Sistema operativo | macOS su Apple Silicon | verificato (sviluppo e test girano qui) |
| Sistema operativo | Linux | non verificato; il codice usa permessi e segnali Unix, quindi dovrebbe funzionare |
| Sistema operativo | Windows | non supportato (API solo Unix) |
| Toolchain Rust | 1.100.0, edition 2024 | fissata in `rust-toolchain.toml`; `rustup` la installa alla prima build |
| `git` | una versione recente | serve per clonare |
| Compilatore C | Xcode Command Line Tools (macOS) o `build-essential` (Linux) | richiesto dalle dipendenze TLS e crittografiche |
| `curl` | qualsiasi | usato nei passi di verifica |

Strumenti opzionali: `shellcheck` (lint degli script), `cargo-audit` (audit delle dipendenze), `openssl` e
`python3` (solo per generare un JWKS di prova), Docker (solo per `scripts/dev-hydra-e2e.sh`).

Installa Rust con `rustup` se non lo hai:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

## 2. Ottenere i sorgenti

```bash
git clone https://github.com/dangranaz/nxm-mcpservers-std.git
cd nxm-mcpservers-std
git switch main        # linea stabile; develop contiene il lavoro in corso
```


## 3. Compilazione

Lo script di build compila il binario release e lo installa in `build/`:

```bash
scripts/build.sh
```

Risultato, per `nxm_server` versione `0.11.0`:

| Percorso | Significato |
|----------|-------------|
| `build/nxm_server-0.11.0` | il binario, modalità `0755` |
| `build/nxm_server` | link simbolico all'ultimo binario costruito |

Rieseguire lo script sostituisce il file della stessa versione, oppure crea un file nuovo se la versione è
cambiata. I binari di altre versioni restano in `build/`, che git non traccia. Il binario viene scritto prima
in un file temporaneo e poi spostato al suo posto, quindi non resta mai a metà.

Alternativa manuale, senza lo script:

```bash
cargo build --release -p nxm_server
# binario: target/release/nxm_server
```

La prima compilazione costruisce tutte le dipendenze e può richiedere diversi minuti (non misurato su una
macchina pulita); le successive sono incrementali.

## 4. Primo avvio e cosa crea

Il server prepara il proprio ambiente prima di servire. Non serve creare nulla a mano. Al primo avvio crea
questi percorsi nella tua home (`$HOME`):

| Percorso | Tipo | Modalità | Contenuto |
|----------|------|----------|-----------|
| `~/.nxm/config/nxm-mcpservers-std.toml` | file | `0600` | configurazione di default |
| `~/.nxm/config/` | directory | `0700` | |
| `~/.nxm/ignore/nxm-mcpservers-std/.nxmignore` | file | `0600` | solo il commento di intestazione |
| `~/.nxm/ignore/nxm-mcpservers-std/` | directory | `0700` | la directory di lavoro |
| `~/.nxm/logs/nxm-mcpservers-std/nxm-mcpservers-std.log` | file | `0600` | il log |
| `~/.nxm/logs/nxm-mcpservers-std/` | directory | `0700` | |

I file esistenti non vengono mai sovrascritti. Per modificare la configurazione vedi [CONFIGURATION_ITA.md](../config/CONFIGURATION_ITA.md)
e il file di esempio [config.example.toml](../config/config.example.toml).

Per provare il server senza toccare la tua home reale, avvialo con un altro `HOME`:

```bash
HOME="$(mktemp -d)" build/nxm_server --transport http
```

## 5. Avvio

### 5.1 stdio (default)

Un client MCP lancia il binario e parla JSON-RPC su stdin e stdout. Registralo nel client con il percorso
assoluto del binario e nessun argomento:

```json
{
  "mcpServers": {
    "nxm-mcpservers-std": {
      "command": "/percorso/assoluto/nxm-mcpservers-std/build/nxm_server",
      "args": []
    }
  }
}
```

Il nome esatto del file e delle chiavi dipende dal client. stdio non usa OAuth. Il server esce con codice 0
quando stdin si chiude.

### 5.2 Streamable HTTP

Il trasporto HTTP richiede un Authorization Server OAuth 2.1. Prima del primo avvio HTTP compila la sezione
`[auth]` (`issuer`, `audience`, `jwks_url`) come descritto in [CONFIGURATION_ITA.md](../config/CONFIGURATION_ITA.md).
Senza, il server esce con codice 1 e scrive la causa nel log.

Avvialo e fermalo con gli script:

```bash
scripts/up.sh      # avvia build/nxm_server --transport http in background
scripts/down.sh    # lo ferma
```

| Script | Comportamento | Codici di uscita |
|--------|---------------|------------------|
| `up.sh` | avvia il server, scrive il pid in `build/nxm_server.pid`, attende fino a 10 secondi la riga `listening` nel log | `0` avviato, `1` già avviato o avvio fallito, `2` binario mancante (esegui `scripts/build.sh`) |
| `down.sh` | invia SIGTERM, attende fino a 5 secondi, poi `kill -9` con un avviso; rimuove il pid file | sempre `0`, anche se nulla era avviato |

`down.sh` non ferma mai un processo il cui comando non contiene `nxm_server`. Gli script scrivono i messaggi
su stderr. Imposta `NXM_BUILD_DIR` per usare una cartella diversa da `build/`, e `NXM_SERVER_BIN` per avviare
un binario diverso.

Senza gli script: `build/nxm_server --transport http`. Gli unici argomenti accettati sono nessuno, oppure
`--transport stdio`, oppure `--transport http`.

## 6. Verifica

### 6.1 stdio

```bash
printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"check","version":"1"}}}' \
  '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"echo","arguments":{"message":"hello"}}}' \
  | build/nxm_server
```

Output atteso, due righe, codice di uscita 0:

```text
{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-06-18","capabilities":{"tools":{}},"serverInfo":{"name":"nxm-mcpservers-std","version":"0.11.0"}}}
{"jsonrpc":"2.0","id":2,"result":{"content":[{"type":"text","text":"hello"}],"isError":false}}
```

### 6.2 HTTP

Con il server avviato e `audience = "http://127.0.0.1:8080/mcp"`:

```bash
# Senza token: deve rispondere 401 con una sfida WWW-Authenticate
curl -si -X POST http://127.0.0.1:8080/mcp | head -3

# Metadati pubblici della risorsa (RFC 9728), nessun token richiesto
curl -s http://127.0.0.1:8080/.well-known/oauth-protected-resource/mcp
```

Atteso: `HTTP/1.1 401 Unauthorized`, un header `www-authenticate: Bearer resource_metadata="http://127.0.0.1:8080/.well-known/oauth-protected-resource/mcp", scope="mcp:tools"`
(lo scope compare quando `required_scopes` è impostato) e un documento JSON con `resource`, `authorization_servers`,
`scopes_supported` e `bearer_methods_supported`. Per una richiesta con un token valido, ottieni il token dal tuo
Authorization Server e invialo come `Authorization: Bearer <token>`.

### 6.3 Riga di avvio nel log

```bash
tail -n 5 ~/.nxm/logs/nxm-mcpservers-std/nxm-mcpservers-std.log
```

Un avvio HTTP sano mostra `INFO nxm_server::startup: server started version="0.11.0"` e
`INFO nxm_server::http: listening addr=127.0.0.1:8080`.

### 6.4 Controlli di sviluppo (opzionali)

```bash
cargo test --workspace --all-targets
scripts/dev-hydra-e2e.sh      # controlli OAuth manuali contro Ory Hydra in Docker; vedi docs/dev/
```

## 7. Aggiornamento, rollback e disinstallazione

Aggiornamento:

```bash
scripts/down.sh
git pull
scripts/build.sh
scripts/up.sh
```

Configurazione, directory di lavoro e log restano. Leggi il `CHANGELOG.md` di ogni crate per le modifiche
alla configurazione.

Rollback: i binari precedenti restano in `build/`. Punta il link alla versione voluta e riavvia:

```bash
scripts/down.sh
ln -sfn nxm_server-0.10.0 build/nxm_server    # esempio: una versione compilata in precedenza
scripts/up.sh
```

Disinstallazione: ferma il server, poi rimuovi ciò che il prodotto ha creato. Controlla ogni percorso prima di
cancellarlo.

```bash
scripts/down.sh
rm -rf build
rm -f  ~/.nxm/config/nxm-mcpservers-std.toml
rm -rf ~/.nxm/ignore/nxm-mcpservers-std
rm -rf ~/.nxm/logs/nxm-mcpservers-std
```

La directory `~/.nxm/` può essere condivisa con altri prodotti NXM: lasciala al suo posto.

## 8. Risoluzione dei problemi

I log sono in `~/.nxm/logs/nxm-mcpservers-std/nxm-mcpservers-std.log`. Il server non scrive nulla su stdout
né su stderr. Un errore di avvio viene registrato come `ERROR … startup failed error=<catena della causa>` e il
processo esce con codice 1.

| Sintomo | Causa probabile | Cosa fare |
|---------|-----------------|-----------|
| `up.sh` esce 2, "binario mancante" | il binario non è mai stato compilato | esegui `scripts/build.sh` |
| `up.sh` esce 1, "terminato prima dell'ascolto" | configurazione non valida, `[auth]` incompleta, JWKS non scaricabile, porta occupata | leggi le ultime righe del log |
| `up.sh` esce 1, "già avviato" | un server è già in esecuzione | `scripts/down.sh`, poi `scripts/up.sh` |
| log: `invalid configuration: http.bind` | `bind` non è un `ip:porta` numerico, oppure non è loopback senza `[auth]` completa | correggi `[http] bind` o completa `[auth]` |
| log: `insecure file permissions` | il file di configurazione o la sua directory è scrivibile da gruppo o altri | `chmod 700 ~/.nxm/config && chmod 600 ~/.nxm/config/nxm-mcpservers-std.toml` |
| log: `configuration file is a symbolic link` | il file o la directory è un link simbolico | sostituiscilo con un file normale |
| log: `configuration file too large` | il file supera 64 KiB | riducilo |
| ogni `POST /mcp` risponde `401` | token assente o non valido | richiedi un token all'Authorization Server con l'`audience` e gli scope configurati |
| `403 insufficient_scope` | al token manca uno scope di `required_scopes` | richiedi lo scope mancante |
| `403` per una richiesta con token valido | l'header `Host` o `Origin` non è `localhost`, `127.0.0.1` o `::1` | chiama il server con un nome di loopback |
| `cargo` segnala un'altra toolchain | `rustup` non ha potuto installare la 1.100.0 | esegui `rustup toolchain install 1.100.0` |

Per condividere un log a scopo diagnostico, invia le ultime righe del file. I segreti (bearer token, JWT, chiavi
come `password`, `secret`, `api_key`, valori dei cookie) vengono sostituiti con `[REDACTED]` prima della
scrittura, ma rileggi l'estratto prima di inviarlo.
