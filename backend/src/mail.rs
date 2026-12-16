use crate::config::Config;
use lettre::message::Mailbox;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

pub struct ServizioMail {
    invio: Option<(Mailbox, AsyncSmtpTransport<Tokio1Executor>)>,
}

impl ServizioMail {
    pub fn da_config(config: &Config) -> Result<Self, String> {
        if config.mail_utente.is_empty() {
            tracing::warn!(
                "Email NON configurate: mancano GYM_MAIL_UTENTE / GYM_MAIL_PASSWORD. Il recupero password non invierà nulla."
            );
            return Ok(Self { invio: None });
        }
        let mittente: Mailbox = config
            .mail_utente
            .parse()
            .map_err(|_| "GYM_MAIL_UTENTE non è un indirizzo email valido.".to_string())?;
        let trasporto = AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&config.mail_host)
            .map_err(|e| format!("Configurazione SMTP non valida: {e}"))?
            .port(config.mail_porta)
            .credentials(Credentials::new(config.mail_utente.clone(), config.mail_password.clone()))
            .build();
        Ok(Self { invio: Some((mittente, trasporto)) })
    }

    pub fn attivo(&self) -> bool {
        self.invio.is_some()
    }

    pub fn invia(&self, destinatario: &str, oggetto: &str, testo: String) {
        let Some((mittente, trasporto)) = &self.invio else {
            return;
        };
        let messaggio = match destinatario.parse::<Mailbox>().map(|a| {
            Message::builder().from(mittente.clone()).to(a).subject(oggetto).body(testo)
        }) {
            Ok(Ok(m)) => m,
            _ => {
                tracing::warn!("Invio email fallito: messaggio non valido");
                return;
            }
        };
        let trasporto = trasporto.clone();
        tokio::spawn(async move {
            if let Err(e) = trasporto.send(messaggio).await {
                tracing::warn!("Invio email fallito: {e}");
            }
        });
    }
}
