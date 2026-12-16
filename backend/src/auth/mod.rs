mod catalogo;

use crate::account;
use crate::errore::{ErroreApi, Risultato};
use crate::estrattori::Json;
use crate::sicurezza::{password, IpClient, UtenteAutenticato};
use crate::stato::StatoApp;
use crate::validazione::testo;
use axum::extract::State;
use axum::routing::{get, post};
use axum::Router;
use chrono::{Duration, Local, NaiveDateTime};
use rand::Rng;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{MySql, QueryBuilder};
use std::sync::LazyLock;

static USERNAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z0-9_.-]{3,30}$").unwrap());
static EMAIL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[^ \t\n\x0B\x0C\r@]+@[^ \t\n\x0B\x0C\r@]+\.[^ \t\n\x0B\x0C\r@]{2,}$").unwrap()
});
const ALFABETO: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const VALIDITA_MINUTI: i64 = 15;

pub fn router() -> Router<StatoApp> {
    Router::new()
        .route("/registrati", post(registrati))
        .route("/accedi", post(accedi))
        .route("/recupera/richiedi", post(richiedi_reset))
        .route("/recupera/conferma", post(conferma_reset))
        .route("/io", get(io))
        .route("/email", post(imposta_email))
        .route("/account/elimina", post(elimina_account))
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Richiesta {
    #[serde(deserialize_with = "testo")]
    username: Option<String>,
    #[serde(deserialize_with = "testo")]
    password: Option<String>,
    #[serde(deserialize_with = "testo")]
    codice_invito: Option<String>,
    #[serde(deserialize_with = "testo")]
    email: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RichiestaReset {
    #[serde(deserialize_with = "testo")]
    email: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct ConfermaReset {
    #[serde(deserialize_with = "testo")]
    email: Option<String>,
    #[serde(deserialize_with = "testo")]
    codice: Option<String>,
    #[serde(deserialize_with = "testo")]
    nuova_password: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Conferma {
    #[serde(deserialize_with = "testo")]
    password: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct CambioEmail {
    #[serde(deserialize_with = "testo")]
    email: Option<String>,
    #[serde(deserialize_with = "testo")]
    password: Option<String>,
}

#[derive(Serialize)]
struct Sessione {
    token: String,
    username: String,
}

#[derive(Serialize)]
struct Io {
    username: String,
    #[serde(deserialize_with = "testo")]
    email: Option<String>,
}

async fn registrati(
    State(stato): State<StatoApp>,
    IpClient(ip): IpClient,
    Json(r): Json<Richiesta>,
) -> Risultato<Json<Sessione>> {
    let nome = normalizza(r.username.as_deref());
    if !USERNAME.is_match(&nome) {
        return Err(ErroreApi::richiesta_non_valida(
            "Username da 3 a 30 caratteri: lettere, numeri, punto, trattino e underscore.",
        ));
    }
    let email = controlla_email(r.email.as_deref())?;
    let password = controlla_password(r.password)?;

    if stato.codice_invito.is_empty() {
        return Err(ErroreApi::vietato("Le registrazioni sono chiuse."));
    }
    let chiave_ip = format!("ip:{ip}");
    stato.limitatore.verifica(&chiave_ip, 20)?;
    if !uguali(&stato.codice_invito, r.codice_invito.as_deref().unwrap_or("").trim()) {
        stato.limitatore.fallito(&chiave_ip);
        return Err(ErroreApi::vietato("Codice di invito non valido."));
    }

    if esiste(&stato, "SELECT 1 FROM utente WHERE username = ?", &nome).await? {
        return Err(ErroreApi::conflitto("Username già in uso."));
    }
    if esiste(&stato, "SELECT 1 FROM utente WHERE email = ?", &email).await? {
        return Err(ErroreApi::conflitto("Email già in uso."));
    }

    let hash = password::cifra(password).await?;
    let mut tx = stato.db.begin().await?;
    let id = sqlx::query("INSERT INTO utente (username, email, password_hash, data_creazione) VALUES (?, ?, ?, ?)")
        .bind(&nome)
        .bind(&email)
        .bind(&hash)
        .bind(adesso())
        .execute(&mut *tx)
        .await?
        .last_insert_id() as i64;
    let mut esercizi = QueryBuilder::<MySql>::new("INSERT INTO esercizio (utente_id, gruppo_muscolare, nome) ");
    esercizi.push_values(catalogo::CATALOGO, |mut riga, (gruppo, nome)| {
        riga.push_bind(id).push_bind(*gruppo).push_bind(*nome);
    });
    esercizi.build().execute(&mut *tx).await?;
    tx.commit().await?;

    Ok(Json(sessione(&stato, id, nome)))
}

async fn accedi(
    State(stato): State<StatoApp>,
    IpClient(ip): IpClient,
    Json(r): Json<Richiesta>,
) -> Risultato<Json<Sessione>> {
    let nome = normalizza(r.username.as_deref());
    let chiave_ip = format!("ip:{ip}");
    let chiave_utente = format!("utente:{nome}");
    stato.limitatore.verifica(&chiave_ip, 20)?;
    stato.limitatore.verifica(&chiave_utente, 5)?;

    let utente = sqlx::query_as::<_, (i64, String, String)>(
        "SELECT id, username, password_hash FROM utente WHERE username = ?",
    )
    .bind(&nome)
    .fetch_optional(&stato.db)
    .await?;

    let valido = match (&utente, r.password) {
        (Some((_, _, hash)), Some(p)) => password::corrisponde(p, hash.clone()).await,
        _ => false,
    };
    let Some((id, username, _)) = utente.filter(|_| valido) else {
        stato.limitatore.fallito(&chiave_ip);
        stato.limitatore.fallito(&chiave_utente);
        return Err(ErroreApi::non_autorizzato("Username o password errati."));
    };
    stato.limitatore.azzera(&chiave_utente);
    Ok(Json(sessione(&stato, id, username)))
}

async fn richiedi_reset(
    State(stato): State<StatoApp>,
    IpClient(ip): IpClient,
    Json(r): Json<RichiestaReset>,
) -> Risultato<Json<Value>> {
    let email = normalizza(r.email.as_deref());
    let chiave_ip = format!("resetip:{ip}");
    let chiave_mail = format!("resetmail:{email}");
    stato.limitatore.verifica(&chiave_ip, 10)?;
    stato.limitatore.verifica(&chiave_mail, 3)?;
    stato.limitatore.fallito(&chiave_ip);
    stato.limitatore.fallito(&chiave_mail);

    let utente = sqlx::query_as::<_, (i64, String, String)>("SELECT id, username, email FROM utente WHERE email = ?")
        .bind(&email)
        .fetch_optional(&stato.db)
        .await?;
    let Some((id, username, indirizzo)) = utente.filter(|_| stato.mail.attivo()) else {
        return Ok(Json(json!({ "ok": true })));
    };

    let codice = nuovo_codice();
    let hash = password::cifra(normalizza_codice(Some(&codice))).await?;
    sqlx::query("UPDATE utente SET reset_codice_hash = ?, reset_scadenza = ? WHERE id = ?")
        .bind(hash)
        .bind(adesso() + Duration::minutes(VALIDITA_MINUTI))
        .bind(id)
        .execute(&stato.db)
        .await?;
    stato.mail.invia(
        &indirizzo,
        "GymTracker: codice per reimpostare la password",
        format!(
            "Ciao {username},\n\n\
             il tuo codice per reimpostare la password è:\n\n    {codice}\n\n\
             Vale {VALIDITA_MINUTI} minuti e si può usare una sola volta.\n\
             Se non l'hai richiesto tu, ignora questa email: la tua password non è cambiata.\n"
        ),
    );
    Ok(Json(json!({ "ok": true })))
}

async fn conferma_reset(
    State(stato): State<StatoApp>,
    IpClient(ip): IpClient,
    Json(r): Json<ConfermaReset>,
) -> Risultato<Json<Sessione>> {
    let email = normalizza(r.email.as_deref());
    let chiave_ip = format!("resetip:{ip}");
    let chiave_codice = format!("resetcodice:{email}");
    stato.limitatore.verifica(&chiave_ip, 10)?;
    stato.limitatore.verifica(&chiave_codice, 5)?;
    let nuova_password = controlla_password(r.nuova_password)?;

    let utente = sqlx::query_as::<_, (i64, String, Option<String>, Option<NaiveDateTime>)>(
        "SELECT id, username, reset_codice_hash, reset_scadenza FROM utente WHERE email = ?",
    )
    .bind(&email)
    .fetch_optional(&stato.db)
    .await?;

    let valido = match &utente {
        Some((_, _, Some(hash), Some(scadenza))) if *scadenza > adesso() => {
            password::corrisponde(normalizza_codice(r.codice.as_deref()), hash.clone()).await
        }
        _ => false,
    };
    let Some((id, username, _, _)) = utente.filter(|_| valido) else {
        stato.limitatore.fallito(&chiave_ip);
        stato.limitatore.fallito(&chiave_codice);
        return Err(ErroreApi::non_autorizzato("Email o codice errati, oppure codice scaduto."));
    };
    stato.limitatore.azzera(&chiave_codice);
    stato.limitatore.azzera(&format!("utente:{username}"));

    let hash = password::cifra(nuova_password).await?;
    sqlx::query("UPDATE utente SET password_hash = ?, reset_codice_hash = NULL, reset_scadenza = NULL WHERE id = ?")
        .bind(hash)
        .bind(id)
        .execute(&stato.db)
        .await?;
    Ok(Json(sessione(&stato, id, username)))
}

async fn io(State(stato): State<StatoApp>, utente: UtenteAutenticato) -> Risultato<Json<Io>> {
    let email = sqlx::query_scalar::<_, Option<String>>("SELECT email FROM utente WHERE id = ?")
        .bind(utente.id)
        .fetch_one(&stato.db)
        .await?;
    Ok(Json(Io { username: utente.username, email }))
}

async fn imposta_email(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Json(c): Json<CambioEmail>,
) -> Risultato<()> {
    verifica_password(&stato, &utente, c.password).await?;
    let nuova = controlla_email(c.email.as_deref())?;
    let altro = sqlx::query_scalar::<_, i64>("SELECT id FROM utente WHERE email = ? AND id <> ?")
        .bind(&nuova)
        .bind(utente.id)
        .fetch_optional(&stato.db)
        .await?;
    if altro.is_some() {
        return Err(ErroreApi::conflitto("Email già in uso."));
    }
    sqlx::query("UPDATE utente SET email = ?, reset_codice_hash = NULL, reset_scadenza = NULL WHERE id = ?")
        .bind(&nuova)
        .bind(utente.id)
        .execute(&stato.db)
        .await?;
    Ok(())
}

async fn elimina_account(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Json(c): Json<Conferma>,
) -> Risultato<()> {
    verifica_password(&stato, &utente, c.password).await?;
    account::elimina(&stato.db, utente.id).await?;
    stato.notifiche.annulla_tutti(utente.id);
    Ok(())
}

async fn verifica_password(stato: &StatoApp, utente: &UtenteAutenticato, password: Option<String>) -> Risultato<()> {
    let chiave = format!("utente:{}", utente.username);
    stato.limitatore.verifica(&chiave, 5)?;
    let hash = sqlx::query_scalar::<_, String>("SELECT password_hash FROM utente WHERE id = ?")
        .bind(utente.id)
        .fetch_one(&stato.db)
        .await?;
    let valida = match password {
        Some(p) => password::corrisponde(p, hash).await,
        None => false,
    };
    if !valida {
        stato.limitatore.fallito(&chiave);
        return Err(ErroreApi::vietato("Password errata."));
    }
    stato.limitatore.azzera(&chiave);
    Ok(())
}

async fn esiste(stato: &StatoApp, query: &str, valore: &str) -> Result<bool, sqlx::Error> {
    Ok(sqlx::query(query).bind(valore).fetch_optional(&stato.db).await?.is_some())
}

fn sessione(stato: &StatoApp, id: i64, username: String) -> Sessione {
    Sessione { token: stato.jwt.genera(id), username }
}

fn adesso() -> NaiveDateTime {
    Local::now().naive_local()
}

fn normalizza(testo: Option<&str>) -> String {
    testo.unwrap_or("").trim().to_lowercase()
}

fn controlla_email(email: Option<&str>) -> Risultato<String> {
    let e = normalizza(email);
    if e.encode_utf16().count() > 254 || !EMAIL.is_match(&e) {
        return Err(ErroreApi::richiesta_non_valida("Inserisci un indirizzo email valido."));
    }
    Ok(e)
}

fn controlla_password(password: Option<String>) -> Risultato<String> {
    match password {
        Some(p) if (8..=72).contains(&p.encode_utf16().count()) => Ok(p),
        _ => Err(ErroreApi::richiesta_non_valida("La password deve avere da 8 a 72 caratteri.")),
    }
}

fn nuovo_codice() -> String {
    let mut rng = rand::rng();
    let mut codice = String::with_capacity(9);
    for i in 0..8 {
        if i == 4 {
            codice.push('-');
        }
        codice.push(ALFABETO[rng.random_range(0..ALFABETO.len())] as char);
    }
    codice
}

fn normalizza_codice(codice: Option<&str>) -> String {
    codice
        .unwrap_or("")
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_uppercase()
}

fn uguali(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn codice_ha_il_formato_atteso() {
        let codice = nuovo_codice();
        assert_eq!(codice.len(), 9);
        assert_eq!(&codice[4..5], "-");
        assert!(codice.bytes().filter(|b| *b != b'-').all(|b| ALFABETO.contains(&b)));
    }

    #[test]
    fn normalizza_il_codice_inserito() {
        assert_eq!(normalizza_codice(Some(" abcd-ef 2h ")), "ABCDEF2H");
        assert_eq!(normalizza_codice(None), "");
    }

    #[test]
    fn valida_email_come_java() {
        assert_eq!(controlla_email(Some("  Mario@Esempio.IT ")).unwrap(), "mario@esempio.it");
        for errata in ["", "mario", "mario@esempio", "mario@esempio.i", "ma rio@esempio.it", "a@b@c.it"] {
            assert!(controlla_email(Some(errata)).is_err(), "{errata}");
        }
    }

    #[test]
    fn valida_username_e_password() {
        assert!(USERNAME.is_match("mario.rossi_1-a"));
        assert!(!USERNAME.is_match("ma"));
        assert!(!USERNAME.is_match("màrio"));
        assert!(controlla_password(Some("1234567".into())).is_err());
        assert!(controlla_password(Some("12345678".into())).is_ok());
        assert!(controlla_password(Some("x".repeat(73))).is_err());
        assert!(controlla_password(None).is_err());
    }

    #[test]
    fn confronto_a_tempo_costante() {
        assert!(uguali("invito", "invito"));
        assert!(!uguali("invito", "invitO"));
        assert!(!uguali("invito", "invit"));
    }

    #[test]
    fn catalogo_senza_duplicati() {
        let mut nomi: Vec<String> = catalogo::CATALOGO.iter().map(|(_, n)| n.to_lowercase()).collect();
        let totale = nomi.len();
        nomi.sort();
        nomi.dedup();
        assert_eq!(nomi.len(), totale);
    }
}
