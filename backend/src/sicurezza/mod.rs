pub mod jwt;

use crate::errore::ErroreApi;
use crate::stato::StatoApp;
use axum::extract::FromRequestParts;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;

pub struct UtenteAutenticato {
    pub id: i64,
    pub username: String,
}

impl FromRequestParts<StatoApp> for UtenteAutenticato {
    type Rejection = ErroreApi;

    async fn from_request_parts(parts: &mut Parts, stato: &StatoApp) -> Result<Self, Self::Rejection> {
        let id = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .and_then(|t| stato.jwt.leggi_utente_id(t))
            .ok_or_else(ErroreApi::non_autenticato)?;
        let (id, username) = sqlx::query_as::<_, (i64, String)>("SELECT id, username FROM utente WHERE id = ?")
            .bind(id)
            .fetch_optional(&stato.db)
            .await?
            .ok_or_else(ErroreApi::non_autenticato)?;
        Ok(Self { id, username })
    }
}
