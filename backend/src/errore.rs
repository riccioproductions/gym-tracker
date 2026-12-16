use axum::extract::rejection::{JsonRejection, PathRejection, QueryRejection};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;
use std::borrow::Cow;

#[derive(Debug)]
pub struct ErroreApi {
    pub stato: StatusCode,
    pub messaggio: Cow<'static, str>,
}

pub type Risultato<T> = Result<T, ErroreApi>;

impl ErroreApi {
    pub fn nuovo(stato: StatusCode, messaggio: impl Into<Cow<'static, str>>) -> Self {
        Self { stato, messaggio: messaggio.into() }
    }

    pub fn richiesta_non_valida(messaggio: impl Into<Cow<'static, str>>) -> Self {
        Self::nuovo(StatusCode::BAD_REQUEST, messaggio)
    }

    pub fn non_trovato(messaggio: impl Into<Cow<'static, str>>) -> Self {
        Self::nuovo(StatusCode::NOT_FOUND, messaggio)
    }

    pub fn conflitto(messaggio: impl Into<Cow<'static, str>>) -> Self {
        Self::nuovo(StatusCode::CONFLICT, messaggio)
    }

    pub fn vietato(messaggio: impl Into<Cow<'static, str>>) -> Self {
        Self::nuovo(StatusCode::FORBIDDEN, messaggio)
    }

    pub fn non_autorizzato(messaggio: impl Into<Cow<'static, str>>) -> Self {
        Self::nuovo(StatusCode::UNAUTHORIZED, messaggio)
    }

    pub fn non_autenticato() -> Self {
        Self::nuovo(StatusCode::UNAUTHORIZED, "Sessione scaduta: accedi di nuovo.")
    }

    pub fn interno() -> Self {
        Self::nuovo(StatusCode::INTERNAL_SERVER_ERROR, "Errore interno. Riprova più tardi.")
    }
}

impl IntoResponse for ErroreApi {
    fn into_response(self) -> Response {
        (self.stato, axum::Json(json!({ "messaggio": self.messaggio }))).into_response()
    }
}

impl From<sqlx::Error> for ErroreApi {
    fn from(e: sqlx::Error) -> Self {
        if let sqlx::Error::Database(db) = &e {
            let causa = db.message().to_lowercase();
            if causa.contains("duplicate") || causa.contains("unique") {
                return Self::conflitto("Esiste già un elemento con questo nome.");
            }
            if causa.contains("data too long") {
                return Self::richiesta_non_valida("Uno dei testi inseriti è troppo lungo.");
            }
            if causa.contains("cannot delete or update") {
                return Self::conflitto(
                    "Impossibile eliminare: l'elemento è collegato ad altri dati (ad esempio allenamenti già registrati).",
                );
            }
            if db.kind() != sqlx::error::ErrorKind::Other {
                tracing::warn!("Violazione di integrità non classificata: {causa}");
                return Self::richiesta_non_valida("Dati non validi.");
            }
        }
        tracing::error!("Errore del database: {e}");
        Self::interno()
    }
}

impl From<JsonRejection> for ErroreApi {
    fn from(e: JsonRejection) -> Self {
        match e {
            JsonRejection::MissingJsonContentType(_) => {
                Self::nuovo(StatusCode::UNSUPPORTED_MEDIA_TYPE, "Richiesta non valida")
            }
            _ => Self::richiesta_non_valida("Dati non validi."),
        }
    }
}

impl From<PathRejection> for ErroreApi {
    fn from(_: PathRejection) -> Self {
        Self::richiesta_non_valida("Valore non valido.")
    }
}

impl From<QueryRejection> for ErroreApi {
    fn from(_: QueryRejection) -> Self {
        Self::richiesta_non_valida("Valore non valido.")
    }
}
