use crate::errore::{ErroreApi, Risultato};
use crate::estrattori::{Json, Path};
use crate::modello::Esercizio;
use crate::sicurezza::UtenteAutenticato;
use crate::stato::StatoApp;
use crate::validazione::{lunghezza_massima, obbligatorio, testo};
use axum::extract::State;
use axum::routing::{get, put};
use axum::Router;
use serde::Deserialize;
use sqlx::MySqlConnection;

pub fn router() -> Router<StatoApp> {
    Router::new()
        .route("/esercizi", get(tutti).post(crea))
        .route("/esercizi/{id}", put(modifica).delete(elimina))
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CorpoEsercizio {
    #[serde(deserialize_with = "testo")]
    pub nome: Option<String>,
    #[serde(deserialize_with = "testo")]
    pub gruppo_muscolare: Option<String>,
}

impl CorpoEsercizio {
    pub fn valida(&self) -> Risultato<()> {
        obbligatorio(&self.nome, "Il nome dell'esercizio è obbligatorio.")?;
        lunghezza_massima(&self.nome, 100, "Il nome dell'esercizio può avere al massimo 100 caratteri.")?;
        lunghezza_massima(&self.gruppo_muscolare, 50, "Il gruppo muscolare può avere al massimo 50 caratteri.")
    }
}

pub async fn trova(conn: &mut MySqlConnection, id: i64, utente_id: i64) -> Risultato<Esercizio> {
    sqlx::query_as::<_, Esercizio>("SELECT id, nome, gruppo_muscolare FROM esercizio WHERE id = ? AND utente_id = ?")
        .bind(id)
        .bind(utente_id)
        .fetch_optional(conn)
        .await?
        .ok_or_else(|| ErroreApi::richiesta_non_valida(format!("Esercizio non trovato: {id}")))
}

async fn tutti(State(stato): State<StatoApp>, utente: UtenteAutenticato) -> Risultato<Json<Vec<Esercizio>>> {
    let esercizi = sqlx::query_as::<_, Esercizio>(
        "SELECT id, nome, gruppo_muscolare FROM esercizio WHERE utente_id = ? ORDER BY nome",
    )
    .bind(utente.id)
    .fetch_all(&stato.db)
    .await?;
    Ok(Json(esercizi))
}

async fn crea(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Json(corpo): Json<CorpoEsercizio>,
) -> Risultato<Json<Esercizio>> {
    corpo.valida()?;
    let nome = corpo.nome.unwrap_or_default();
    let id = sqlx::query("INSERT INTO esercizio (nome, gruppo_muscolare, utente_id) VALUES (?, ?, ?)")
        .bind(&nome)
        .bind(&corpo.gruppo_muscolare)
        .bind(utente.id)
        .execute(&stato.db)
        .await?
        .last_insert_id() as i64;
    Ok(Json(Esercizio { id, nome, gruppo_muscolare: corpo.gruppo_muscolare }))
}

async fn modifica(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Path(id): Path<i64>,
    Json(corpo): Json<CorpoEsercizio>,
) -> Risultato<Json<Esercizio>> {
    corpo.valida()?;
    let mut conn = stato.db.acquire().await?;
    trova(&mut conn, id, utente.id).await?;
    let nome = corpo.nome.unwrap_or_default();
    sqlx::query("UPDATE esercizio SET nome = ?, gruppo_muscolare = ? WHERE id = ?")
        .bind(&nome)
        .bind(&corpo.gruppo_muscolare)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(Json(Esercizio { id, nome, gruppo_muscolare: corpo.gruppo_muscolare }))
}

async fn elimina(State(stato): State<StatoApp>, utente: UtenteAutenticato, Path(id): Path<i64>) -> Risultato<()> {
    let mut conn = stato.db.acquire().await?;
    trova(&mut conn, id, utente.id).await?;
    sqlx::query("DELETE FROM esercizio WHERE id = ?").bind(id).execute(&mut *conn).await?;
    Ok(())
}
