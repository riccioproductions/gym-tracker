# Gym Tracker

Diario di allenamento self-hosted: schede, serie, recuperi, storico e progressi. Backend scritto in **Rust**, frontend in Vue 3, installabile sul telefono come PWA.

![Rust](https://img.shields.io/badge/Rust-B7410E?style=for-the-badge&logo=rust&logoColor=white)
![Vue.js](https://img.shields.io/badge/Vue.js-42b883?style=for-the-badge&logo=vuedotjs&logoColor=white)
![Vite](https://img.shields.io/badge/Vite-646CFF?style=for-the-badge&logo=vite&logoColor=white)
![MySQL](https://img.shields.io/badge/MySQL-4479A1?style=for-the-badge&logo=mysql&logoColor=white)
![Docker](https://img.shields.io/badge/Docker-2496ED?style=for-the-badge&logo=docker&logoColor=white)
![PWA](https://img.shields.io/badge/PWA-5A0FC8?style=for-the-badge&logo=pwa&logoColor=white)

<p>
  <img src="docs/mockups/01-schede.png" width="240" alt="Schede">
  <img src="docs/mockups/02-allenamento.png" width="240" alt="Allenamento">
  <img src="docs/mockups/03-storico.png" width="240" alt="Storico">
</p>
<p>
  <img src="docs/mockups/04-andamento-carico.png" width="240" alt="Andamento del carico">
  <img src="docs/mockups/05-peso-corporeo.png" width="240" alt="Peso corporeo">
  <img src="docs/mockups/06-impostazioni.png" width="240" alt="Impostazioni">
</p>

## Funzionalità

- Creare schede divise in giorni ed esercizi
- Registrare serie, ripetizioni e peso durante l'allenamento, anche con il server spento
- Ricevere una notifica alla fine del recupero, anche a schermo spento
- Gestire esercizi unilaterali e serie di avvicinamento
- Ricevere suggerimenti sul carico in base al rep range
- Consultare lo storico, l'andamento dei carichi, i record personali e il peso corporeo
- Esportare e importare i dati in JSON
- Usare l'app in più utenti, con registrazione tramite codice invito

## Tecnologie

- Backend: Rust (axum, sqlx)
- Frontend: Vue 3, Vite
- Database: MySQL 8
- Deploy: Docker

## Installazione

Servono solo Docker e Docker Compose.

1. Clonare il repository in una cartella dedicata:

   ```bash
   mkdir gym && cd gym
   git clone https://github.com/riccioproductions/gym-tracker.git
   ```

2. Creare nella cartella `gym` il file `docker-compose.yml`:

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
       build: ./gym-tracker
       image: gymtracker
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

3. Creare accanto il file `.env`:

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

4. Avviare:

   ```bash
   docker compose up -d --build
   ```

5. Aprire `http://localhost:8080` e registrarsi con il codice invito.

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
