use crate::errore::{ErroreApi, Risultato};
use crate::estrattori::{Json, Path};
use crate::modello::{self, Giorno, Ordinamento, RigaScheda, Scheda};
use crate::sicurezza::UtenteAutenticato;
use crate::stato::StatoApp;
use crate::validazione::{intero, intervallo, lunghezza_massima, obbligatorio, presente, testo};
use axum::extract::State;
use axum::routing::{get, put};
use axum::Router;
use chrono::{Local, NaiveDate};
use serde::Deserialize;
use sqlx::MySqlConnection;

pub fn router() -> Router<StatoApp> {
    Router::new()
        .route("/schede", get(tutte).post(crea))
        .route("/schede/{id}", get(una).put(modifica).delete(elimina))
        .route("/schede/{id}/giorni", get(giorni).post(crea_giorno))
        .route("/schede/{id}/giorni/{giorno_id}", put(modifica_giorno).delete(elimina_giorno))
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CorpoScheda {
    #[serde(deserialize_with = "testo")]
    pub nome: Option<String>,
    #[serde(deserialize_with = "testo")]
    pub descrizione: Option<String>,
    #[serde(deserialize_with = "presente")]
    pub data_creazione: Option<Option<NaiveDate>>,
}

impl CorpoScheda {
    pub fn valida(&self) -> Risultato<()> {
        obbligatorio(&self.nome, "Il nome della scheda è obbligatorio.")?;
        lunghezza_massima(&self.nome, 100, "Il nome della scheda può avere al massimo 100 caratteri.")?;
        lunghezza_massima(&self.descrizione, 255, "La descrizione può avere al massimo 255 caratteri.")
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct CorpoGiorno {
    pub nome: Option<String>,
    #[serde(deserialize_with = "intero")]
    pub ordine: Option<i32>,
}

impl CorpoGiorno {
    pub fn valida(&self) -> Risultato<()> {
        obbligatorio(&self.nome, "Il nome del giorno è obbligatorio.")?;
        lunghezza_massima(&self.nome, 100, "Il nome del giorno può avere al massimo 100 caratteri.")?;
        intervallo(self.ordine, 0, 1000, "L'ordine non è valido.", "L'ordine non è valido.")
    }
}

const SELEZIONE_SCHEDA: &str = "SELECT id, nome, descrizione, data_creazione FROM scheda";

pub async fn trova(conn: &mut MySqlConnection, id: i64, utente_id: i64) -> Risultato<RigaScheda> {
    sqlx::query_as::<_, RigaScheda>(&format!("{SELEZIONE_SCHEDA} WHERE id = ? AND utente_id = ?"))
        .bind(id)
        .bind(utente_id)
        .fetch_optional(conn)
        .await?
        .ok_or_else(|| ErroreApi::richiesta_non_valida(format!("Scheda non trovata: {id}")))
}

pub async fn trova_giorno(conn: &mut MySqlConnection, id: i64, utente_id: i64, blocca: bool) -> Risultato<()> {
    let blocco = if blocca { " FOR UPDATE" } else { "" };
    sqlx::query(&format!(
        "SELECT g.id FROM giorno g JOIN scheda s ON s.id = g.scheda_id WHERE g.id = ? AND s.utente_id = ?{blocco}"
    ))
    .bind(id)
    .bind(utente_id)
    .fetch_optional(conn)
    .await?
    .map(|_| ())
    .ok_or_else(|| ErroreApi::richiesta_non_valida(format!("Giorno non trovato: {id}")))
}

async fn completa(conn: &mut MySqlConnection, riga: RigaScheda) -> Risultato<Scheda> {
    Ok(modello::schede_complete(conn, vec![riga]).await?.remove(0))
}

async fn tutte(State(stato): State<StatoApp>, utente: UtenteAutenticato) -> Risultato<Json<Vec<Scheda>>> {
    let mut conn = stato.db.acquire().await?;
    let righe = sqlx::query_as::<_, RigaScheda>(&format!("{SELEZIONE_SCHEDA} WHERE utente_id = ? ORDER BY id DESC"))
        .bind(utente.id)
        .fetch_all(&mut *conn)
        .await?;
    Ok(Json(modello::schede_complete(&mut conn, righe).await?))
}

async fn una(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Path(id): Path<i64>,
) -> Risultato<Json<Scheda>> {
    let mut conn = stato.db.acquire().await?;
    let riga = trova(&mut conn, id, utente.id).await?;
    Ok(Json(completa(&mut conn, riga).await?))
}

async fn crea(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Json(corpo): Json<CorpoScheda>,
) -> Risultato<Json<Scheda>> {
    corpo.valida()?;
    let nome = corpo.nome.unwrap_or_default();
    let data_creazione = corpo.data_creazione.unwrap_or_else(|| Some(Local::now().date_naive()));
    let id = sqlx::query("INSERT INTO scheda (nome, descrizione, data_creazione, utente_id) VALUES (?, ?, ?, ?)")
        .bind(&nome)
        .bind(&corpo.descrizione)
        .bind(data_creazione)
        .bind(utente.id)
        .execute(&stato.db)
        .await?
        .last_insert_id() as i64;
    Ok(Json(Scheda { id, nome, descrizione: corpo.descrizione, data_creazione, giorni: Vec::new() }))
}

async fn modifica(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Path(id): Path<i64>,
    Json(corpo): Json<CorpoScheda>,
) -> Risultato<Json<Scheda>> {
    corpo.valida()?;
    let mut conn = stato.db.acquire().await?;
    trova(&mut conn, id, utente.id).await?;
    sqlx::query("UPDATE scheda SET nome = ?, descrizione = ? WHERE id = ?")
        .bind(&corpo.nome)
        .bind(&corpo.descrizione)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    let riga = trova(&mut conn, id, utente.id).await?;
    Ok(Json(completa(&mut conn, riga).await?))
}

async fn elimina(State(stato): State<StatoApp>, utente: UtenteAutenticato, Path(id): Path<i64>) -> Risultato<()> {
    let mut tx = stato.db.begin().await?;
    trova(&mut tx, id, utente.id).await?;
    for query in [
        "DELETE eg FROM esercizio_giorno eg JOIN giorno g ON g.id = eg.giorno_id WHERE g.scheda_id = ?",
        "DELETE FROM giorno WHERE scheda_id = ?",
        "DELETE FROM scheda WHERE id = ?",
    ] {
        sqlx::query(query).bind(id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}

async fn giorni(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Path(scheda_id): Path<i64>,
) -> Risultato<Json<Vec<Giorno>>> {
    let mut conn = stato.db.acquire().await?;
    trova(&mut conn, scheda_id, utente.id).await?;
    let giorni = modello::giorni_delle_schede(&mut conn, &[scheda_id], Ordinamento::Posizione).await?;
    Ok(Json(giorni.into_iter().map(|(_, g)| g).collect()))
}

async fn crea_giorno(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Path(scheda_id): Path<i64>,
    Json(corpo): Json<CorpoGiorno>,
) -> Risultato<Json<Giorno>> {
    corpo.valida()?;
    let mut tx = stato.db.begin().await?;
    trova(&mut tx, scheda_id, utente.id).await?;
    let ordine = sqlx::query_scalar::<_, i64>(
        "SELECT CAST(COALESCE(MAX(ordine), 0) + 1 AS SIGNED) FROM giorno WHERE scheda_id = ?",
    )
    .bind(scheda_id)
    .fetch_one(&mut *tx)
    .await? as i32;
    let nome = corpo.nome.unwrap_or_default();
    let id = sqlx::query("INSERT INTO giorno (nome, ordine, scheda_id) VALUES (?, ?, ?)")
        .bind(&nome)
        .bind(ordine)
        .bind(scheda_id)
        .execute(&mut *tx)
        .await?
        .last_insert_id() as i64;
    tx.commit().await?;
    Ok(Json(Giorno { id, nome, ordine: Some(ordine), esercizi: Vec::new() }))
}

async fn modifica_giorno(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Path((scheda_id, id)): Path<(i64, i64)>,
    Json(corpo): Json<CorpoGiorno>,
) -> Risultato<Json<Giorno>> {
    corpo.valida()?;
    let mut conn = stato.db.acquire().await?;
    trova(&mut conn, scheda_id, utente.id).await?;
    trova_giorno(&mut conn, id, utente.id, false).await?;
    sqlx::query("UPDATE giorno SET nome = ?, ordine = COALESCE(?, ordine), scheda_id = ? WHERE id = ?")
        .bind(&corpo.nome)
        .bind(corpo.ordine)
        .bind(scheda_id)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(Json(modello::giorno(&mut conn, id).await?))
}

async fn elimina_giorno(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Path((_, id)): Path<(i64, i64)>,
) -> Risultato<()> {
    let mut tx = stato.db.begin().await?;
    trova_giorno(&mut tx, id, utente.id, false).await?;
    sqlx::query("DELETE FROM esercizio_giorno WHERE giorno_id = ?").bind(id).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM giorno WHERE id = ?").bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}
