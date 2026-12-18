<div align="center">

# GYM⚡TRACKER

**Diario di allenamento self-hosted.** Schede, serie, recuperi, storico e progressi, in una PWA pensata per essere usata in palestra.

[![Rust](https://img.shields.io/badge/Backend-Rust%20%2B%20axum-B7410E?logo=rust&logoColor=white)](#stack-tecnologico)
[![Vue 3](https://img.shields.io/badge/Frontend-Vue%203%20%2B%20Vite-42b883?logo=vuedotjs&logoColor=white)](#stack-tecnologico)
[![MySQL](https://img.shields.io/badge/DB-MySQL%208-4479A1?logo=mysql&logoColor=white)](#stack-tecnologico)
[![Docker](https://img.shields.io/badge/Deploy-Docker-2496ED?logo=docker&logoColor=white)](#installazione-con-docker)
[![PWA](https://img.shields.io/badge/PWA-iOS%20%7C%20Android-5A0FC8?logo=pwa&logoColor=white)](#pwa-e-notifiche)

<img src="docs/mockups/02-allenamento.png" alt="Schermata allenamento" width="260">

</div>

---

## Indice

- [Panoramica](#panoramica)
- [Funzionalità](#funzionalità)
- [Mockup](#mockup)
- [Stack tecnologico](#stack-tecnologico)
- [Architettura](#architettura)
- [Installazione con Docker](#installazione-con-docker)
- [Configurazione](#configurazione)
- [Sviluppo locale](#sviluppo-locale)
- [Deploy in produzione](#deploy-in-produzione)
- [PWA e notifiche](#pwa-e-notifiche)
- [Backup e ripristino](#backup-e-ripristino)
- [Struttura del repository](#struttura-del-repository)
- [Roadmap](#roadmap)

---

## Panoramica

Gym Tracker è un'applicazione web multiutente per pianificare e registrare gli allenamenti in palestra. Si installa sulla Home dello smartphone come una vera app (PWA), funziona anche a schermo spento grazie alle notifiche push e conserva tutti i dati sul server dell'utente: nessun cloud di terze parti, nessun abbonamento.

L'interfaccia segue uno stile **Liquid Glass** con un unico colore d'accento ed è pensata per l'uso con una sola mano, senza funzioni nascoste in menu complicati.

## Funzionalità

### Allenamento

- **Schede, giorni ed esercizi** organizzabili a piacere, con riordino atomico gestito dal server
- **Contatori incrementabili** per ripetizioni e peso, oltre all'input manuale
- **Timer di recupero** personalizzabile (preimpostati 1:30, 3:00, 5:00) con suono e notifica a fine recupero
- **Serie annullabili e modificabili**, anche dopo la spunta
- **Serie aggiuntive** durante l'allenamento, salvate sul server
- **Esercizi unilaterali**: serie divise in sottoserie SX/DX, ciascuna con il proprio recupero dedicato
- **Serie di avvicinamento** generate in automatico dal carico delle serie allenanti (percentuali, numero di serie e ripetizioni configurabili)
- **Rep range** (ad esempio 4-6) impostabile per esercizio
- **Suggerimento di carico a fine allenamento**: sale se raggiungi il massimo del range in tutte le serie, scende se non raggiungi il minimo anche solo in una; può essere applicato in automatico alla scheda
- **Durata obiettivo** con indicazione della "Fine prevista" durante la sessione
- **"Ultima volta"** su ogni esercizio e riepilogo dell'ultimo allenamento prima di iniziare
- **Esercizi completati compressi** con scorrimento automatico al successivo

### Storico e progressi

- Storico degli allenamenti con data, ora, durata e sforamento rispetto all'obiettivo
- **Grafico dell'andamento del carico** per ogni esercizio
- **Peso corporeo** con una misurazione al giorno, aggiunta e rimozione dal popup
- Per gli esercizi unilaterali è possibile visualizzare solo il lato più debole oppure entrambi i lati

### Account e dati

- **Multiutente** con autenticazione JWT e registrazione protetta da codice invito
- **Recupero password via email**
- **Eliminazione dell'account** con conferma
- **Impostazioni salvate sull'account**, disponibili su qualsiasi dispositivo
- **Backup JSON**: export e import completi (peso corporeo incluso); l'import sovrascrive tutti i dati, senza doppioni

### PWA

- Installabile su iOS e Android, icone adattive (chiara, scura, tinta) e favicon che segue il tema
- Anteprima del link per WhatsApp e Telegram
- Notifiche **Web Push** per la fine del recupero anche con app in background

## Mockup

Schermate principali dell'applicazione.

<table>
  <tr>
    <td align="center"><img src="docs/mockups/01-schede.png" width="230" alt="Schede"><br><sub><b>Schede</b></sub></td>
    <td align="center"><img src="docs/mockups/02-allenamento.png" width="230" alt="Allenamento"><br><sub><b>Allenamento</b></sub></td>
    <td align="center"><img src="docs/mockups/03-storico.png" width="230" alt="Storico"><br><sub><b>Storico</b></sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/mockups/04-andamento-carico.png" width="230" alt="Andamento del carico"><br><sub><b>Andamento del carico</b></sub></td>
    <td align="center"><img src="docs/mockups/05-peso-corporeo.png" width="230" alt="Peso corporeo"><br><sub><b>Peso corporeo</b></sub></td>
    <td align="center"><img src="docs/mockups/06-impostazioni.png" width="230" alt="Impostazioni"><br><sub><b>Impostazioni</b></sub></td>
  </tr>
</table>

## Stack tecnologico

| Livello | Tecnologia |
| --- | --- |
| Backend | Rust, axum, tokio, sqlx (REST API, migrazioni SQL, JWT, bcrypt) |
| Database | MySQL 8.0 |
| Frontend | Vue 3 + Vite |
| Notifiche | Web Push (VAPID, cifratura `aes128gcm`) |
| Email | SMTP (di default Gmail) per il recupero password |
| Deploy | Docker e Docker Compose |

## Architettura

```
┌──────────────┐   HTTPS    ┌──────────────────────────────┐
│ Browser/PWA  │ ─────────► │ Backend Rust (porta 8080)    │
│ Vue 3 + Vite │ ◄───────── │  ├─ API REST /api/*          │
└──────────────┘            │  ├─ File statici del frontend│
        ▲                   │  └─ Web Push, email, JWT     │
        │ Push              └──────────────┬───────────────┘
        └──────────────────────────────────┤
                                           ▼
                                   ┌──────────────┐
                                   │   MySQL 8    │
                                   └──────────────┘
```

Backend e frontend stanno in un'unica immagine Docker: un eseguibile Rust che espone le API e serve i file compilati da Vite. In produzione basta un solo servizio sulla porta `8080`, senza JVM né Node.js. La logica di business (riepiloghi, trend, suggerimenti di carico, ordinamenti, backup) risiede nel backend, mentre il frontend si limita alla presentazione.

Lo schema del database è gestito dalle migrazioni in `backend/migrations`, applicate in automatico a ogni avvio. Il login ha un limitatore di tentativi contro il brute force.

## Installazione con Docker

### Requisiti

- Linux con Docker e Docker Compose
- Un indirizzo raggiungibile in HTTPS (ad esempio dietro un reverse proxy o un tunnel) per l'uso come PWA e per le notifiche push

Rust e Node.js non servono: backend e frontend vengono compilati durante la build dell'immagine.

### Struttura consigliata

Il repository contiene solo l'applicazione con il suo `Dockerfile`. Il `docker-compose.yml` e il file `.env` vivono nella cartella superiore, accanto al clone:

```
gym/
├── docker-compose.yml
├── .env
└── gym-tracker/        questo repository
```

### Avvio

1. Clonare il repository

   ```bash
   mkdir gym && cd gym
   git clone -b rust-backend https://github.com/riccioproductions/gym-tracker.git
   ```

2. Creare `docker-compose.yml` accanto al clone

   <details>
   <summary>Esempio di <code>docker-compose.yml</code></summary>

   ```yaml
   services:
     db:
       image: mysql:8.0
       container_name: gym_mysql
       environment:
         MYSQL_DATABASE: gymtracker
         MYSQL_ROOT_PASSWORD: ${MYSQL_ROOT_PASSWORD}
         MYSQL_USER: gymuser
         MYSQL_PASSWORD: ${MYSQL_PASSWORD}
       volumes:
         - db_data:/var/lib/mysql
       ports:
         - "127.0.0.1:3306:3306"
       healthcheck:
         test: ["CMD-SHELL", "mysqladmin ping -h 127.0.0.1 -uroot -p$$MYSQL_ROOT_PASSWORD --silent"]
         interval: 5s
         timeout: 5s
         retries: 20
         start_period: 20s
       restart: unless-stopped

     backend:
       build: ${BACKEND_BUILD_DIR:-./gym-tracker}
       image: gymtracker
       container_name: gym_backend
       environment:
         DB_HOST: db
         DB_USER: gymuser
         DB_PASSWORD: ${MYSQL_PASSWORD}
         TZ: Europe/Rome
         RUST_LOG: ${RUST_LOG:-info}
         GYM_JWT_SEGRETO: ${GYM_JWT_SEGRETO}
         GYM_CODICE_INVITO: ${GYM_CODICE_INVITO}
         GYM_URL_PUBBLICO: "${GYM_URL_PUBBLICO:-}"
         GYM_PUSH_PUBBLICA: ${GYM_PUSH_PUBBLICA}
         GYM_PUSH_PRIVATA: ${GYM_PUSH_PRIVATA}
         GYM_PUSH_SOGGETTO: ${GYM_PUSH_SOGGETTO}
         GYM_MAIL_UTENTE: "${GYM_MAIL_UTENTE}"
         GYM_MAIL_PASSWORD: "${GYM_MAIL_PASSWORD}"
       ports:
         - "127.0.0.1:8080:8080"
       depends_on:
         db:
           condition: service_healthy
       restart: unless-stopped

   volumes:
     db_data:
   ```

   </details>

3. Creare il file `.env` nella stessa cartella (vedi [Configurazione](#configurazione))

4. Compilare e avviare i servizi

   ```bash
   docker compose up -d --build
   ```

5. Aprire `http://localhost:8080` e registrare il primo utente con il codice invito scelto

La prima build richiede alcuni minuti; le successive riusano le dipendenze già compilate.

Per arrestare tutti i servizi:

```bash
docker compose down
```

I dati restano nel volume Docker `db_data`.

## Configurazione

I segreti e i parametri dell'ambiente passano da variabili d'ambiente, definite nel file `.env` accanto al `docker-compose.yml`. Il file `.env` non va versionato.

| Variabile | Descrizione |
| --- | --- |
| `MYSQL_ROOT_PASSWORD` | Password root di MySQL |
| `MYSQL_PASSWORD` | Password dell'utente `gymuser` usato dal backend |
| `GYM_JWT_SEGRETO` | Segreto per firmare i token JWT (stringa lunga e casuale) |
| `GYM_CODICE_INVITO` | Codice richiesto per registrare nuovi utenti |
| `GYM_URL_PUBBLICO` | URL pubblico dell'app, usato nei link delle email (opzionale) |
| `GYM_PUSH_PUBBLICA` | Chiave pubblica VAPID per le notifiche push |
| `GYM_PUSH_PRIVATA` | Chiave privata VAPID |
| `GYM_PUSH_SOGGETTO` | Soggetto VAPID, ad esempio `mailto:nome@esempio.it` |
| `GYM_MAIL_UTENTE` | Account SMTP per l'invio delle email |
| `GYM_MAIL_PASSWORD` | Password (o app password) dell'account SMTP |
| `BACKEND_BUILD_DIR` | Cartella del repository da compilare (default `./gym-tracker`) |
| `RUST_LOG` | Livello dei log del backend (default `info`) |

Il server SMTP predefinito è Gmail (`smtp.gmail.com:587`): è necessario utilizzare una *app password* e non la password dell'account.

Esempio di `.env`:

```env
MYSQL_ROOT_PASSWORD=password-root-mysql
MYSQL_PASSWORD=password-utente-db
GYM_JWT_SEGRETO=stringa-lunga-e-casuale
GYM_CODICE_INVITO=codice-per-i-nuovi-utenti
GYM_URL_PUBBLICO=https://gym.esempio.it
GYM_PUSH_PUBBLICA=
GYM_PUSH_PRIVATA=
GYM_PUSH_SOGGETTO=mailto:nome@esempio.it
GYM_MAIL_UTENTE=
GYM_MAIL_PASSWORD=
```

Le chiavi VAPID vanno generate una sola volta, ad esempio con:

```bash
npx web-push generate-vapid-keys
```

## Sviluppo locale

Database e backend si avviano con Compose, il frontend con il dev server di Vite, che inoltra le chiamate `/api` al backend su `localhost:8080`.

```bash
docker compose up -d --build

cd gym-tracker/frontend
npm ci
npm run dev
```

Database (`3306`) e backend (`8080`) sono esposti solo su `127.0.0.1`: nulla è raggiungibile dall'esterno finché non viene esposto esplicitamente.

Test del backend, con Rust installato:

```bash
cd gym-tracker/backend
cargo test
```

Log del backend:

```bash
docker compose logs -f backend
```

## Deploy in produzione

L'immagine si compila sulla macchina di sviluppo e si invia già pronta: sul server bastano Docker, `docker-compose.yml` e `.env`, senza sorgenti né compilazione. Le due macchine devono avere la stessa architettura (ad esempio entrambe x86_64).

Dalla macchina di sviluppo:

```bash
docker compose build backend
docker save gymtracker | gzip | ssh utente@server 'gunzip | docker load'
scp docker-compose.yml utente@server:/percorso/gym/
```

Quindi, sul server:

```bash
cd /percorso/gym
docker compose up -d --no-build
```

Gli stessi comandi valgono per la prima installazione e per gli aggiornamenti.

È consigliato un `.env` dedicato alla produzione, con segreti, URL pubblico e chiavi VAPID diversi da quelli di sviluppo. Per l'accesso da internet, collocare l'app dietro un reverse proxy (Nginx, Caddy, Traefik) o un tunnel che fornisca HTTPS e inoltri verso la porta `8080`.

## PWA e notifiche

Per utilizzare Gym Tracker come app:

1. Aprire l'indirizzo HTTPS dell'app in **Safari** (iPhone) o **Chrome** (Android)
2. Aggiungere l'app alla schermata Home
3. Aprire l'app dall'icona sulla Home e consentire le notifiche

Le notifiche di fine recupero arrivano tramite Web Push dal backend, quindi funzionano anche a schermo spento. Non serve installare nient'altro.

Su iPhone le notifiche push funzionano solo se l'app è stata aggiunta alla Home e il sito è servito in HTTPS.

## Backup e ripristino

Da **Impostazioni** è possibile:

- **Esportare** tutti i dati dell'account in un file JSON (schede, esercizi, allenamenti, serie, peso corporeo); le impostazioni restano salvate sull'account e non fanno parte del file
- **Importare** un backup: l'import **sovrascrive** tutti i dati dell'account, senza creare doppioni, anche partendo da un backup più vecchio

Per un backup completo del database dal server:

```bash
docker exec gym_mysql sh -c 'mysqldump -uroot -p"$MYSQL_ROOT_PASSWORD" --single-transaction --no-tablespaces gymtracker' > backup.sql
```

## Struttura del repository

```
gym-tracker/
├── backend/
│   ├── src/
│   │   ├── auth/             Accesso, registrazione, recupero password, account
│   │   ├── sicurezza/        JWT, password, limitatore di tentativi
│   │   ├── api.rs            Composizione delle rotte /api
│   │   ├── schede.rs, esercizi.rs, esercizi_giorno.rs
│   │   ├── allenamenti.rs, storico.rs, suggerimenti.rs
│   │   ├── peso.rs, impostazioni.rs, backup.rs
│   │   └── notifiche.rs, mail.rs
│   ├── migrations/           Schema del database
│   └── Cargo.toml
├── frontend/                 Sorgenti Vue 3 + Vite
│   ├── src/views/            Schede, Allenamento, Storico, Esercizi, Impostazioni, Login
│   ├── src/components/       Stepper, RestDock, ExerciseCard, modali
│   ├── src/composables/      Timer, push, sync, impostazioni, autenticazione
│   └── public/               Icone PWA, manifest, service worker
├── docs/mockups/             Immagini usate in questo README
└── Dockerfile                Build multi-stage (Node.js, Rust, Debian slim)
```

## Roadmap

- [x] Multiutente con codice invito
- [x] Notifiche Web Push di fine recupero
- [x] Esercizi unilaterali e serie di avvicinamento
- [x] Rep range e suggerimenti di carico
- [x] Grafici di carico e peso corporeo
- [x] Backup JSON completo
- [x] Restyling Liquid Glass
- [ ] Colore d'accento selezionabile dalle Impostazioni

---

<div align="center">

Gym Tracker

</div>
