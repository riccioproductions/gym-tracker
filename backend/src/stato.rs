use crate::sicurezza::jwt::ServizioJwt;
use sqlx::MySqlPool;
use std::sync::Arc;

#[derive(Clone)]
pub struct StatoApp {
    pub db: MySqlPool,
    pub jwt: Arc<ServizioJwt>,
    pub url_pubblico: Arc<str>,
    pub pagina: Option<Arc<str>>,
}
