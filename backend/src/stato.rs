use crate::mail::ServizioMail;
use crate::notifiche::ServizioNotifiche;
use crate::sicurezza::jwt::ServizioJwt;
use crate::sicurezza::limitatore::LimitatoreTentativi;
use sqlx::MySqlPool;
use std::sync::Arc;

#[derive(Clone)]
pub struct StatoApp {
    pub db: MySqlPool,
    pub jwt: Arc<ServizioJwt>,
    pub limitatore: Arc<LimitatoreTentativi>,
    pub mail: Arc<ServizioMail>,
    pub notifiche: Arc<ServizioNotifiche>,
    pub codice_invito: Arc<str>,
    pub url_pubblico: Arc<str>,
    pub pagina: Option<Arc<str>>,
}
