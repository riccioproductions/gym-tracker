use std::env;

pub struct Config {
    pub porta: u16,
    pub db_host: String,
    pub db_porta: u16,
    pub db_nome: String,
    pub db_utente: String,
    pub db_password: String,
    pub jwt_segreto: String,
    pub jwt_durata_giorni: i64,
    pub url_pubblico: String,
    pub cors_origini: Vec<String>,
    pub cartella_statica: String,
    pub codice_invito: String,
    pub mail_host: String,
    pub mail_porta: u16,
    pub mail_utente: String,
    pub mail_password: String,
    pub push_pubblica: String,
    pub push_privata: String,
    pub push_soggetto: String,
}

fn var(nome: &str, predefinito: &str) -> String {
    env::var(nome).unwrap_or_else(|_| predefinito.to_string())
}

fn numero<T: std::str::FromStr>(nome: &str, predefinito: T) -> Result<T, String> {
    match env::var(nome) {
        Ok(v) => v.trim().parse().map_err(|_| format!("Valore non valido per {nome}.")),
        Err(_) => Ok(predefinito),
    }
}

impl Config {
    pub fn da_ambiente() -> Result<Self, String> {
        Ok(Self {
            porta: numero("PORT", 8080)?,
            db_host: var("DB_HOST", "localhost"),
            db_porta: numero("DB_PORT", 3306)?,
            db_nome: var("DB_NAME", "gymtracker"),
            db_utente: var("DB_USER", "root"),
            db_password: var("DB_PASSWORD", ""),
            jwt_segreto: var("GYM_JWT_SEGRETO", ""),
            jwt_durata_giorni: numero("GYM_JWT_DURATA_GIORNI", 30)?,
            url_pubblico: var("GYM_URL_PUBBLICO", "").trim().trim_end_matches('/').to_string(),
            cors_origini: var("GYM_CORS_ORIGINI", "http://localhost:5173,http://127.0.0.1:5173")
                .split(',')
                .map(|o| o.trim().to_string())
                .filter(|o| !o.is_empty())
                .collect(),
            cartella_statica: var("GYM_CARTELLA_STATICA", "static"),
            codice_invito: var("GYM_CODICE_INVITO", "").trim().to_string(),
            mail_host: var("GYM_MAIL_HOST", "smtp.gmail.com"),
            mail_porta: numero("GYM_MAIL_PORTA", 587)?,
            mail_utente: var("GYM_MAIL_UTENTE", "").trim().to_string(),
            mail_password: var("GYM_MAIL_PASSWORD", ""),
            push_pubblica: var("GYM_PUSH_PUBBLICA", "").trim().to_string(),
            push_privata: var("GYM_PUSH_PRIVATA", "").trim().to_string(),
            push_soggetto: var("GYM_PUSH_SOGGETTO", ""),
        })
    }
}
