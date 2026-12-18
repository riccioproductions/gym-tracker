mod account;
mod allenamenti;
mod api;
mod auth;
mod backup;
mod config;
mod errore;
mod esercizi;
mod esercizi_giorno;
mod estrattori;
mod impostazioni;
mod mail;
mod modello;
mod notifiche;
mod pagina;
mod peso;
mod record;
mod recupero;
mod schede;
mod sicurezza;
mod sintesi;
mod stato;
mod storico;
mod suggerimenti;
mod validazione;

use axum::routing::get;
use axum::Router;
use config::Config;
use mail::ServizioMail;
use sicurezza::jwt::ServizioJwt;
use sicurezza::limitatore::LimitatoreTentativi;
use sqlx::mysql::{MySqlConnectOptions, MySqlPoolOptions};
use stato::StatoApp;
use std::error::Error;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tower_http::services::ServeDir;
use tower_http::trace::TraceLayer;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .with_ansi(std::io::IsTerminal::is_terminal(&std::io::stdout()))
        .init();

    let config = Config::da_ambiente()?;
    let jwt = ServizioJwt::nuovo(&config.jwt_segreto, config.jwt_durata_giorni)?;
    let mail = ServizioMail::da_config(&config)?;

    let db = MySqlPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(10))
        .connect_with(
            MySqlConnectOptions::new()
                .host(&config.db_host)
                .port(config.db_porta)
                .username(&config.db_utente)
                .password(&config.db_password)
                .database(&config.db_nome),
        )
        .await?;
    sqlx::migrate!("./migrations").run(&db).await?;
    let notifiche = notifiche::ServizioNotifiche::nuovo(&config, db.clone())?;

    let cartella = Path::new(&config.cartella_statica);
    let pagina = std::fs::read_to_string(cartella.join("index.html")).ok().map(Arc::from);
    if pagina.is_none() {
        tracing::warn!("index.html non trovato in {}", cartella.display());
    }

    let stato = StatoApp {
        db,
        jwt: Arc::new(jwt),
        limitatore: Arc::new(LimitatoreTentativi::default()),
        mail: Arc::new(mail),
        notifiche: Arc::new(notifiche),
        codice_invito: Arc::from(config.codice_invito.as_str()),
        url_pubblico: Arc::from(config.url_pubblico.as_str()),
        pagina,
    };

    let app = Router::new()
        .route("/", get(pagina::pagina))
        .route("/index.html", get(pagina::pagina))
        .nest("/api", api::router(&config.cors_origini))
        .fallback_service(ServeDir::new(cartella))
        .layer(axum::middleware::from_fn(pagina::durata_in_cache))
        .layer(TraceLayer::new_for_http())
        .with_state(stato);

    let ascoltatore = tokio::net::TcpListener::bind(("0.0.0.0", config.porta)).await?;
    tracing::info!("In ascolto sulla porta {}", config.porta);
    axum::serve(ascoltatore, app.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(segnale_di_arresto())
        .await?;
    Ok(())
}

async fn segnale_di_arresto() {
    let mut sigterm = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        .expect("impossibile intercettare SIGTERM");
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = sigterm.recv() => {}
    }
}
