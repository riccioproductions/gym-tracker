pub mod jwt;
pub mod limitatore;
pub mod password;

use crate::errore::ErroreApi;
use crate::stato::StatoApp;
use axum::extract::FromRequestParts;
use axum::http::header::AUTHORIZATION;
use axum::extract::ConnectInfo;
use axum::http::request::Parts;
use axum::http::HeaderMap;
use std::net::SocketAddr;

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

pub struct IpClient(pub String);

impl<S: Send + Sync> FromRequestParts<S> for IpClient {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        let remoto = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|c| c.0.ip().to_string())
            .unwrap_or_default();
        Ok(Self(ip_da_intestazioni(&parts.headers).unwrap_or(remoto)))
    }
}

fn ip_da_intestazioni(intestazioni: &HeaderMap) -> Option<String> {
    let valore = |nome: &str| {
        intestazioni
            .get(nome)
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|v| !v.is_empty())
    };
    if let Some(cf) = valore("cf-connecting-ip") {
        return Some(cf.to_string());
    }
    valore("x-forwarded-for").and_then(|xff| xff.rsplit(',').next()).map(|ip| ip.trim().to_string())
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn preferisce_cloudflare() {
        let mut h = HeaderMap::new();
        h.insert("cf-connecting-ip", "1.1.1.1".parse().unwrap());
        h.insert("x-forwarded-for", "2.2.2.2".parse().unwrap());
        assert_eq!(ip_da_intestazioni(&h).as_deref(), Some("1.1.1.1"));
    }

    #[test]
    fn usa_ultimo_forwarded_for() {
        let mut h = HeaderMap::new();
        h.insert("x-forwarded-for", "9.9.9.9, 3.3.3.3".parse().unwrap());
        assert_eq!(ip_da_intestazioni(&h).as_deref(), Some("3.3.3.3"));
        assert_eq!(ip_da_intestazioni(&HeaderMap::new()), None);
    }
}
