<div align="center">

<img src="frontend/public/og-image.png" alt="Gym Tracker" width="280">

**Diario di allenamento self-hosted.** Schede, serie, recuperi, storico e progressi, in una PWA pensata per essere usata in palestra.

[![Backend](https://img.shields.io/badge/Backend-Rust-B7410E?logo=rust&logoColor=white)](#tecnologie)
[![Frontend](https://img.shields.io/badge/Frontend-Vue%203%20%2B%20Vite-42b883?logo=vuedotjs&logoColor=white)](#tecnologie)
[![DB](https://img.shields.io/badge/DB-MySQL%208-4479A1?logo=mysql&logoColor=white)](#tecnologie)
[![Deploy](https://img.shields.io/badge/Deploy-Docker-2496ED?logo=docker&logoColor=white)](#installazione)
[![PWA](https://img.shields.io/badge/PWA-iOS%20%7C%20Android-5A0FC8?logo=pwa&logoColor=white)](#uso-sul-telefono)
[![Licenza](https://img.shields.io/badge/Licenza-MIT-green)](LICENSE)

<img src="docs/mockups/03-allenamento-in-corso.png" alt="Schermata allenamento" width="260">

</div>

---

## Indice

- [Funzionalità](#funzionalità)
- [Mockup](#mockup)
- [Tecnologie](#tecnologie)
- [Installazione](#installazione)
- [Configurazione](#configurazione)
- [Uso sul telefono](#uso-sul-telefono)
- [Sviluppo](#sviluppo)
- [Licenza](#licenza)

---

## Funzionalità

- Creare schede divise in giorni ed esercizi
- Registrare serie, ripetizioni e peso durante l'allenamento, anche con il server spento
- Ricevere una notifica alla fine del recupero, anche a schermo spento
- Gestire esercizi unilaterali e serie di avvicinamento
- Ricevere suggerimenti sul carico in base al rep range
- Consultare lo storico, l'andamento dei carichi, i record personali e il peso corporeo
- Esportare e importare i dati in JSON
- Usare l'app in più utenti, con registrazione tramite codice invito

## Mockup

<table>
  <tr>
    <td align="center"><img src="docs/mockups/01-schede.png" width="230" alt="Schede"><br><sub><b>Schede</b></sub></td>
    <td align="center"><img src="docs/mockups/02-home-allenamento.png" width="230" alt="Home allenamento"><br><sub><b>Home allenamento</b></sub></td>
    <td align="center"><img src="docs/mockups/03-allenamento-in-corso.png" width="230" alt="Allenamento in corso"><br><sub><b>Allenamento in corso</b></sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/mockups/04-storico.png" width="230" alt="Storico"><br><sub><b>Storico</b></sub></td>
    <td align="center"><img src="docs/mockups/05-andamento-carico.png" width="230" alt="Andamento del carico"><br><sub><b>Andamento del carico</b></sub></td>
    <td align="center"><img src="docs/mockups/06-peso-corporeo.png" width="230" alt="Peso corporeo"><br><sub><b>Peso corporeo</b></sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/mockups/07-impostazioni.png" width="230" alt="Impostazioni"><br><sub><b>Impostazioni</b></sub></td>
    <td align="center"><img src="docs/mockups/08-impostazioni-allenamento.png" width="230" alt="Impostazioni allenamento"><br><sub><b>Impostazioni allenamento</b></sub></td>
    <td align="center"><img src="docs/mockups/09-aspetto.png" width="230" alt="Aspetto"><br><sub><b>Aspetto</b></sub></td>
  </tr>
</table>

## Tecnologie

- Backend: Rust (axum, sqlx)
- Frontend: Vue 3, Vite
- Database: MySQL 8
- Deploy: Docker

## Installazione

Servono solo Docker e Docker Compose. L'immagine è disponibile per `amd64` e `arm64`.

1. Creare in una cartella dedicata il file `docker-compose.yml`:

   <details>
   <summary>docker-compose.yml</summary>

   ```yaml
   services:
     db:
       image: mysql:8.4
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
       image: ghcr.io/riccioproductions/gym-tracker:2.0.0
       container_name: gym_backend
       environment:
         DB_HOST: db
         DB_USER: gymuser
         DB_PASSWORD: ${MYSQL_PASSWORD}
         TZ: Europe/Rome
         RUST_LOG: info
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

2. Creare accanto il file `.env`:

   ```env
   MYSQL_ROOT_PASSWORD=
   MYSQL_PASSWORD=
   GYM_JWT_SEGRETO=
   GYM_CODICE_INVITO=
   GYM_URL_PUBBLICO=
   GYM_PUSH_PUBBLICA=
   GYM_PUSH_PRIVATA=
   GYM_PUSH_SOGGETTO=mailto:nome@esempio.it
   GYM_MAIL_UTENTE=
   GYM_MAIL_PASSWORD=
   ```

3. Avviare:

   ```bash
   docker compose up -d
   ```

4. Aprire `http://localhost:8080` e registrarsi con il codice invito.

Per aggiornare, cambiare la versione in `docker-compose.yml` e rieseguire `docker compose up -d`.

## Configurazione

| Variabile | Descrizione |
| --- | --- |
| `MYSQL_ROOT_PASSWORD` | Password root di MySQL |
| `MYSQL_PASSWORD` | Password dell'utente usato dal backend |
| `GYM_JWT_SEGRETO` | Stringa lunga e casuale per firmare i token |
| `GYM_CODICE_INVITO` | Codice richiesto per registrarsi |
| `GYM_URL_PUBBLICO` | Indirizzo pubblico, usato nei link delle email |
| `GYM_PUSH_PUBBLICA`, `GYM_PUSH_PRIVATA` | Chiavi VAPID, da generare con `npx web-push generate-vapid-keys` |
| `GYM_PUSH_SOGGETTO` | Contatto associato alle notifiche push |
| `GYM_MAIL_UTENTE`, `GYM_MAIL_PASSWORD` | Account Gmail e relativa app password, per il recupero password |

## Uso sul telefono

Aprire l'app in Safari (iPhone) o Chrome (Android), aggiungerla alla schermata Home e consentire le notifiche. Serve un indirizzo HTTPS, ad esempio tramite reverse proxy o tunnel.

## Sviluppo

Clonare il repository e compilare l'immagine:

```bash
git clone https://github.com/riccioproductions/gym-tracker.git
docker build -t gymtracker gym-tracker
```

Avviare il frontend con ricaricamento automatico, lasciando attivi i container:

```bash
cd gym-tracker/frontend
npm ci
npm run dev
```

Eseguire i test:

```bash
cd gym-tracker/backend && cargo test
cd gym-tracker/frontend && npm test
```

## Licenza

Distribuito con licenza [MIT](LICENSE).

Le licenze delle dipendenze sono in [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).
