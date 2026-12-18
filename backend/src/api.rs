use crate::auth;
use crate::errore::ErroreApi;
use crate::{allenamenti, backup, notifiche, esercizi, esercizi_giorno, impostazioni, peso, schede, sintesi, storico, suggerimenti};
use crate::sicurezza::UtenteAutenticato;
use crate::stato::StatoApp;
use axum::http::Method;
use axum::Router;
use std::time::Duration;
use tower_http::cors::{AllowOrigin, CorsLayer};

pub fn router(cors_origini: &[String]) -> Router<StatoApp> {
    let origini = cors_origini.iter().filter_map(|o| o.parse().ok()).collect::<Vec<_>>();
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(origini))
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE, Method::OPTIONS])
        .allow_headers([axum::http::header::AUTHORIZATION, axum::http::header::CONTENT_TYPE])
        .max_age(Duration::from_secs(3600));

    Router::new()
        .nest("/auth", auth::router())
        .merge(esercizi::router())
        .merge(schede::router())
        .merge(esercizi_giorno::router())
        .merge(allenamenti::router())
        .merge(storico::router())
        .merge(sintesi::router())
        .merge(suggerimenti::router())
        .merge(impostazioni::router())
        .merge(peso::router())
        .merge(backup::router())
        .merge(notifiche::router())
        .fallback(non_trovato)
        .layer(cors)
}

async fn non_trovato(_: UtenteAutenticato) -> ErroreApi {
    ErroreApi::non_trovato("Richiesta non valida")
}
