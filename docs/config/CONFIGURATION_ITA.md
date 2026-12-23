# nxm-mcpservers-std — Configurazione

Versione inglese: [CONFIGURATION_ENG.md](CONFIGURATION_ENG.md)

Riferimento completo del file di configurazione, della directory di lavoro con `.nxmignore` e dei log.
Un esempio pronto all'uso è [config.example.toml](config.example.toml); l'esempio coincide con i valori di default
ed è controllato da un test (`crates/nxm_config/tests/example.rs`). L'installazione è in
[HOW_TO_INSTALL_ITA.md](../install/HOW_TO_INSTALL_ITA.md).

## 1. Percorsi e precedenza

Sono coinvolte quattro directory. Non vanno confuse:

| Ruolo | Percorso | Creata da |
|-------|----------|-----------|
| Directory di installazione | il repository clonato; il binario è in `build/` | tu (`git clone`, `scripts/build.sh`) |
| Directory di configurazione utente | `~/.nxm/config/` | il server, modalità `0700` |
| Directory di lavoro del prodotto | `~/.nxm/ignore/nxm-mcpservers-std/` (`[workspace] dir`) | il server, modalità `0700` |
| Directory dei log | `~/.nxm/logs/nxm-mcpservers-std/` | il server, modalità `0700` |

Non esiste una directory di configurazione di sistema.

- **File:** `~/.nxm/config/nxm-mcpservers-std.toml`, TOML. `~` è la home presa da `$HOME`.
- **Precedenza:** esiste una sola fonte. Il server legge il file; se manca lo crea con i valori di default.
  Non ci sono variabili d'ambiente né opzioni da riga di comando che sovrascrivano un valore. L'unica opzione da riga di comando
  è `--transport stdio|http`, che non è un valore di configurazione.
- **Percorso diverso da quello standard:** avvia il server con un altro `HOME`. L'intero albero (`.nxm/config`, `.nxm/ignore`, `.nxm/logs`)
  si troverà sotto quella directory:

  ```bash
  HOME=/srv/nxm-sandbox build/nxm_server --transport http
  ```

- **Proprietà e permessi:** il file appartiene all'utente che esegue il server. Il server rifiuta una directory di configurazione
  o un file scrivibili da gruppo o altri, un file più grande di 64 KiB e un link simbolico al posto del file.
  Usa la modalità `0700` per la directory e `0600` per il file.
- **Segreti:** la configurazione non ne contiene. La sezione `[auth]` contiene URL pubblici; i token di accesso vengono dal tuo
  Authorization Server e viaggiano solo nell'header `Authorization` delle richieste. Non mettere credenziali negli URL: un URL con
  utente, password o frammento viene rifiutato.
- **Le chiavi sconosciute** vengono rifiutate: una chiave scritta male ferma il server invece di essere ignorata.

## 2. Comportamento della ricarica

La directory di configurazione è osservata. Dopo 200 ms senza altre modifiche il file viene riletto.

- Una modifica valida di `logging.level` viene applicata subito, senza riavvio.
- La modifica di qualunque altra chiave viene letta ma ha effetto solo dopo un riavvio (`scripts/down.sh`, `scripts/up.sh`).
- Un file non valido, troppo grande o cancellato lascia in vigore l'ultima configurazione valida e scrive `WARN nxm_config::watch` nel log. Il file non viene mai ricreato mentre il server gira.

## 3. Riferimento delle opzioni

Obbligatorie: nessuna per stdio. Per HTTP serve `[auth]` (`issuer`, `audience`, `jwks_url`).

| Chiave | Tipo | Default | Valori accettati e vincoli |
|--------|------|---------|----------------------------|
| `server.name` | stringa | `"nxm-mcpservers-std"` | non vuota; il nome comunicato ai client MCP |
| `workspace.dir` | stringa | `"~/.nxm/ignore/nxm-mcpservers-std"` | `~`, `~/<percorso>` o un percorso assoluto; nessun componente `..`; non vuota |
| `http.bind` | stringa | `"127.0.0.1:8080"` | `ip:porta` numerico (IPv4, o IPv6 come `[::1]:8080`); `localhost` non è accettato; un indirizzo non loopback richiede `[auth]` completa |
| `logging.level` | stringa | `"info"` | `error`, `warn`, `info`, `debug`, `trace` (minuscolo) |
| `auth.issuer` | stringa | non impostata | URL dell'Authorization Server (RFC 8414); `https://`, oppure `http://` solo su loopback; senza utente, password, frammento né query |
| `auth.audience` | stringa | non impostata | URL della risorsa per cui i token sono emessi; `https://`, oppure `http://` solo su loopback; senza utente, password né frammento |
| `auth.jwks_url` | stringa | non impostata | URL delle chiavi di firma (JWKS); `https://`, oppure `http://` solo su loopback; senza utente, password né frammento |
| `auth.required_scopes` | lista di stringhe | vuota | fino a 32 scope; ciascuno non vuoto, solo i caratteri ammessi da RFC 6749 §3.3, senza duplicati; richiede `issuer`, `audience` e `jwks_url` |

Interazioni da ricordare:

- `issuer`, `audience` e `jwks_url` sono tutti presenti o tutti assenti. Una `[auth]` parziale viene rifiutata.
- Con HTTP e sicurezza attiva (il default), il server scarica il JWKS prima del bind. Non parte (codice di uscita 1) se `[auth]` è
  incompleta, il JWKS non si scarica o non contiene chiavi usabili (RSA con RS256, o EC P-256 con ES256).
- stdio ignora del tutto `[auth]`.
- Il percorso di `audience` decide la rotta dei metadati: per `audience = "https://mcp.example.com/mcp"` è
  `/.well-known/oauth-protected-resource/mcp`.
- Limite noto: il trasporto HTTP accetta solo gli `Host` `localhost`, `127.0.0.1` e `::1`. Un bind non loopback raggiunto con un
  nome host pubblico risponde `403`. Derivare gli host consentiti da `audience` non è ancora implementato
  (vedi la [roadmap](../ROADMAP_ITA.md)).
- `workspace.dir` viene espansa all'avvio del server; una directory esistente e un `.nxmignore` esistente non vengono mai modificati.

## 4. Scenari comuni

Uso locale su stdio: nessuna modifica, bastano i default.

HTTP su loopback, con un Authorization Server sulla stessa macchina:

```toml
[http]
bind = "127.0.0.1:8080"

[auth]
issuer = "http://127.0.0.1:4444"
audience = "http://127.0.0.1:8080/mcp"
jwks_url = "http://127.0.0.1:4444/.well-known/jwks.json"
required_scopes = ["mcp:tools"]
```

HTTP dietro HTTPS (stile produzione):

```toml
[http]
bind = "0.0.0.0:8080"          # non loopback: [auth] deve essere completa

[auth]
issuer = "https://as.example.com"
audience = "https://mcp.example.com/mcp"
jwks_url = "https://as.example.com/.well-known/jwks.json"
required_scopes = ["mcp:tools"]
```

Directory di lavoro di un tool specifico e log più dettagliati:

```toml
[workspace]
dir = "~/.nxm/ignore/my-tool"

[logging]
level = "debug"
```

## 5. Prompt predefinito per un agente di coding

Copia questo prompt a un agente di coding perché crei la configurazione al posto tuo.

```text
Stai configurando il server MCP nxm-mcpservers-std su questa macchina.

1. Prima ispeziona. Leggi docs/config/CONFIGURATION_ITA.md e docs/config/config.example.toml nel repository.
   Controlla se esistono già ~/.nxm/config/nxm-mcpservers-std.toml, ~/.nxm/ignore/nxm-mcpservers-std/ e
   ~/.nxm/logs/nxm-mcpservers-std/, e leggi l'eventuale configurazione esistente.
2. Non sovrascrivere nulla di ciò che esiste. Se il file di configurazione esiste già, mostrami le
   differenze che proponi e chiedi prima di modificarlo.
3. Se non esiste, crea ~/.nxm/config/nxm-mcpservers-std.toml (directory modalità 0700, file modalità
   0600) da docs/config/config.example.toml. Mantieni i default salvo mia indicazione diversa. Per
   la sezione [auth] usa solo valori che ti do io. Se non te li ho dati, lascia [auth] commentata e dimmi
   che il trasporto HTTP non parte senza. Non inventare mai issuer, URL, token o credenziali.
4. Crea la directory di lavoro indicata in [workspace] dir (default ~/.nxm/ignore/nxm-mcpservers-std/, modalità
   0700) e, dentro, il file .nxmignore (modalità 0600) con esattamente questo contenuto:
     # .nxmignore for nxm-mcpservers-std
     # One path pattern per line. Lines starting with # are comments.
     # Exclusion only: this file is not a security boundary.
5. Crea la directory dei log ~/.nxm/logs/nxm-mcpservers-std/ con modalità 0700 se manca. Non usare sudo
   e non cambiare i permessi di nulla fuori da ~/.nxm/.
6. Valida: esegui `cargo test -p nxm_config --test example` nel repository, poi avvia il server per un
   istante (`HOME=<una directory temporanea> build/nxm_server --transport stdio < /dev/null`) oppure, per la
   home reale, controlla le ultime righe di ~/.nxm/logs/nxm-mcpservers-std/nxm-mcpservers-std.log per errori.
7. Riporta ogni file e directory che hai creato o modificato, con la modalità, e tutto ciò che hai lasciato a me da decidere.
```

## 6. Il file `.nxmignore`

- **Scopo:** una lista di esclusioni che sta nella directory di lavoro del prodotto (`[workspace] dir`). Serve a dire
  ai tool NXM quali percorsi di quella directory saltare.
- **Chi lo legge oggi:** nessun tool, per ora. Il server crea il file e non lo modifica mai. L'unico tool, `echo`, non tocca file.
  Il file è pronto per i tool che lavoreranno con la directory (vedi la [roadmap](../ROADMAP_ITA.md)).
- **Dove:** nella radice della directory di lavoro, per default `~/.nxm/ignore/nxm-mcpservers-std/.nxmignore`. La directory è il
  valore di `workspace.dir`, espanso all'avvio. I tool specifici usano la propria directory e il proprio file.
- **Contenuto creato:** tre righe di commento (vedi il prompt qui sopra). Modalità `0600`; la directory è `0700`.
- **Sintassi:** un pattern di percorso per riga; una riga che inizia con `#` è un commento. Il server non ha un motore di corrispondenza,
  quindi regole di matching, precedenza e negazione le definisce il tool che legge il file. Non assumere la semantica di `.gitignore`.
- **Relazione con `.gitignore`:** nessuna. Git non legge `.nxmignore` e `.nxmignore` non legge `.gitignore`.
- **Da committare o locale:** locale. Sta nella tua home, fuori da qualsiasi repository, e viene creato in automatico.
- **Sicurezza:** esclude percorsi; non è un confine di sicurezza. Non farci affidamento per nascondere segreti.

## 7. Log

- **Directory:** `~/.nxm/logs/nxm-mcpservers-std/`, modalità `0700`. **File:** `nxm-mcpservers-std.log`, modalità `0600`. Il percorso sta sotto la home
  (`$HOME`); l'unico modo per spostarlo è avviare con un altro `HOME`.
- **Destinazione:** solo file. Il server non scrive mai log su stdout né su stderr, così stdio resta pulito per il protocollo.
- **Formato:** una riga leggibile per evento:

  ```text
  2026-12-22T16:12:45.648762Z  INFO nxm_server::http: listening addr=127.0.0.1:18081
  ```

- **Livelli:** `error`, `warn`, `info`, `debug`, `trace`, impostati da `logging.level`. Finché la configurazione non è letta il livello è `info`.
  Una modifica si applica a caldo. A livello `trace`, librerie esterne al progetto possono scrivere indirizzi di rete.
- **Rotazione e conservazione:** per dimensione. Un file che supererebbe 10 MiB viene rinominato `<nome>.1`, i precedenti scalano fino a `<nome>.5`; il più vecchio viene
  cancellato. Entrambi i valori sono fissi nel codice (`DEFAULT_MAX_FILE_BYTES`, `DEFAULT_MAX_FILES`), non configurabili.
- **Sicurezza:** un link simbolico al posto della directory o del file di log viene rifiutato; i file esistenti vengono estesi, mai troncati.
- **Quale log leggere:**

  | Guasto | Cosa cercare |
  |--------|--------------|
  | avvio, configurazione | `ERROR … startup failed error=<catena della causa>`, `invalid configuration: <chiave>`, `insecure file permissions` |
  | ricarica della configurazione | `WARN nxm_config::watch`, `configuration reloaded` |
  | OAuth e JWKS | righe `nxm_auth::jwks` (`JWKS refreshed`), esiti `401`/`403` |
  | esecuzione | righe `nxm_server::http` e `nxm_server::startup` |

- **Dati sensibili:** bearer token, stringhe in forma di JWT e valori di chiavi come `authorization`, `token`, `password`,
  `secret`, `client_secret`, `api_key`, `cookie` sono sostituiti con `[REDACTED]`; i caratteri di controllo sono sottoposti a escape, quindi un evento è sempre una riga.
- **Condividere un log:** invia solo le ultime righe pertinenti, dopo averle lette. Rimuovi nomi host e indirizzi che consideri privati.
