mod api;
mod config;
mod errore;
mod estrattori;
mod pagina;
mod sicurezza;
mod stato;

use axum::routing::get;
use axum::Router;
use config::Config;
use sicurezza::jwt::ServizioJwt;
use sqlx::mysql::{MySqlConnectOptions, MySqlPoolOptions};
use stato::StatoApp;
use std::error::Error;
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

    let cartella = Path::new(&config.cartella_statica);
    let pagina = std::fs::read_to_string(cartella.join("index.html")).ok().map(Arc::from);
    if pagina.is_none() {
        tracing::warn!("index.html non trovato in {}", cartella.display());
    }

    let stato = StatoApp {
        db,
        jwt: Arc::new(jwt),
        url_pubblico: Arc::from(config.url_pubblico.as_str()),
        pagina,
    };

    let app = Router::new()
        .route("/", get(pagina::pagina))
        .route("/index.html", get(pagina::pagina))
        .nest("/api", api::router(&config.cors_origini))
        .fallback_service(ServeDir::new(cartella))
        .layer(TraceLayer::new_for_http())
        .with_state(stato);

    let ascoltatore = tokio::net::TcpListener::bind(("0.0.0.0", config.porta)).await?;
    tracing::info!("In ascolto sulla porta {}", config.porta);
    axum::serve(ascoltatore, app)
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
