use crate::errore::{ErroreApi, Risultato};
use crate::estrattori::{Json, Path, Query};
use crate::modello::{adesso, data_ora};
use crate::record::{self, NuovoRecord};
use crate::schede::trova_giorno;
use crate::sicurezza::UtenteAutenticato;
use crate::stato::StatoApp;
use crate::validazione::{decimale, intero, testo};
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::Router;
use chrono::{NaiveDateTime, TimeDelta};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, MySql, MySqlConnection, QueryBuilder};
use std::collections::{BTreeMap, HashMap};

const MAX_SERIE: i32 = 100;
const MAX_AVVICINAMENTO: i32 = 10;
const MAX_RITARDO_SECONDI: i64 = 30 * 24 * 3600;

pub fn router() -> Router<StatoApp> {
    Router::new()
        .route("/allenamenti/in-corso", get(in_corso))
        .route("/allenamenti/recenti", get(recenti))
        .route("/allenamenti/avvia/{id}", post(avvia))
        .route("/allenamenti/{id}", get(dettaglio).delete(elimina))
        .route("/allenamenti/{id}/termina", put(termina))
        .route("/allenamenti/{id}/serie", get(serie).post(registra_serie))
        .route("/allenamenti/{id}/serie/{secondo}", put(modifica_serie).delete(elimina_serie))
        .route("/allenamenti/{id}/serie-extra/{secondo}", put(imposta_extra))
        .route("/allenamenti/{id}/avvicinamento", get(avvicinamento))
        .route("/allenamenti/{id}/avvicinamento/{secondo}/{indice}", put(segna_avvicinamento).delete(togli_avvicinamento))
}

#[derive(Serialize)]
pub struct GiornoRif {
    pub id: i64,
    pub nome: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AllenamentoDto {
    pub id: i64,
    pub giorno: GiornoRif,
    #[serde(serialize_with = "data_ora::serialize")]
    pub data_inizio: Option<NaiveDateTime>,
    #[serde(serialize_with = "data_ora::serialize")]
    pub data_fine: Option<NaiveDateTime>,
    pub stato: Option<String>,
    pub serie_extra: BTreeMap<i64, Option<i32>>,
}

#[derive(Serialize)]
pub struct EsercizioGiornoRif {
    pub id: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SerieDto {
    pub id: i64,
    pub esercizio_giorno: EsercizioGiornoRif,
    pub nome_esercizio: Option<String>,
    pub numero_serie: Option<i32>,
    pub lato: Option<String>,
    pub ripetizioni_effettuate: Option<i32>,
    pub carico_effettivo: Option<f64>,
    #[serde(serialize_with = "data_ora::serialize")]
    pub timestamp_completamento: Option<NaiveDateTime>,
}

#[derive(Serialize)]
struct SerieRegistrata {
    #[serde(flatten)]
    serie: SerieDto,
    record: Option<NuovoRecord>,
}

#[derive(FromRow)]
pub struct RigaAllenamento {
    pub id: i64,
    pub giorno_id: i64,
    pub giorno_nome: String,
    pub data_inizio: Option<NaiveDateTime>,
    pub data_fine: Option<NaiveDateTime>,
    pub stato: Option<String>,
}

#[derive(FromRow)]
struct RigaSerie {
    id: i64,
    esercizio_giorno_id: i64,
    nome_esercizio: Option<String>,
    numero_serie: Option<i32>,
    lato: Option<String>,
    ripetizioni_effettuate: Option<i32>,
    carico_effettivo: Option<f64>,
    timestamp_completamento: Option<NaiveDateTime>,
}

impl From<RigaSerie> for SerieDto {
    fn from(r: RigaSerie) -> Self {
        Self {
            id: r.id,
            esercizio_giorno: EsercizioGiornoRif { id: r.esercizio_giorno_id },
            nome_esercizio: r.nome_esercizio,
            numero_serie: r.numero_serie,
            lato: r.lato,
            ripetizioni_effettuate: r.ripetizioni_effettuate,
            carico_effettivo: r.carico_effettivo,
            timestamp_completamento: r.timestamp_completamento,
        }
    }
}

#[derive(Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
struct AvvicinamentoDto {
    esercizio_giorno_id: i64,
    indice: i32,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct NuovaSerie {
    #[serde(deserialize_with = "intero")]
    esercizio_giorno_id: Option<i64>,
    #[serde(deserialize_with = "intero")]
    numero_serie: Option<i32>,
    #[serde(deserialize_with = "intero")]
    ripetizioni_effettuate: Option<i32>,
    #[serde(deserialize_with = "decimale")]
    carico_effettivo: Option<f64>,
    #[serde(deserialize_with = "testo")]
    lato: Option<String>,
    #[serde(deserialize_with = "intero")]
    secondi_fa: Option<i64>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct ModificaSerie {
    #[serde(deserialize_with = "intero")]
    ripetizioni_effettuate: Option<i32>,
    #[serde(deserialize_with = "decimale")]
    carico_effettivo: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct ParametriAvvio {
    codice: Option<String>,
    secondi_fa: Option<i64>,
    offline: bool,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct ParametriFine {
    secondi_fa: Option<i64>,
}

#[derive(Deserialize)]
struct ParametriExtra {
    quantita: i32,
}

pub const SELEZIONE_ALLENAMENTO: &str = "SELECT a.id, a.giorno_id, g.nome AS giorno_nome, a.data_inizio, a.data_fine, \
     CAST(a.stato AS CHAR) AS stato FROM allenamento a JOIN giorno g ON g.id = a.giorno_id";

const SELEZIONE_SERIE: &str = "SELECT id, esercizio_giorno_id, nome_esercizio, numero_serie, lato, \
     ripetizioni_effettuate, carico_effettivo, timestamp_completamento FROM serie_eseguita";

pub async fn completa(
    conn: &mut MySqlConnection,
    righe: Vec<RigaAllenamento>,
) -> Result<Vec<AllenamentoDto>, sqlx::Error> {
    let mut extra: HashMap<i64, BTreeMap<i64, Option<i32>>> = HashMap::new();
    if !righe.is_empty() {
        let mut qb = QueryBuilder::<MySql>::new(
            "SELECT allenamento_id, esercizio_giorno_id, quantita FROM allenamento_serie_extra WHERE allenamento_id IN (",
        );
        let mut separati = qb.separated(", ");
        for r in &righe {
            separati.push_bind(r.id);
        }
        separati.push_unseparated(")");
        for (allenamento, eg, quantita) in qb.build_query_as::<(i64, i64, Option<i32>)>().fetch_all(&mut *conn).await? {
            extra.entry(allenamento).or_default().insert(eg, quantita);
        }
    }
    Ok(righe
        .into_iter()
        .map(|r| AllenamentoDto {
            serie_extra: extra.remove(&r.id).unwrap_or_default(),
            id: r.id,
            giorno: GiornoRif { id: r.giorno_id, nome: r.giorno_nome },
            data_inizio: r.data_inizio,
            data_fine: r.data_fine,
            stato: r.stato,
        })
        .collect())
}

async fn dto(conn: &mut MySqlConnection, riga: RigaAllenamento) -> Result<AllenamentoDto, sqlx::Error> {
    Ok(completa(conn, vec![riga]).await?.remove(0))
}

pub async fn trova(conn: &mut MySqlConnection, id: i64, utente_id: i64, blocca: bool) -> Risultato<RigaAllenamento> {
    let blocco = if blocca { " FOR UPDATE" } else { "" };
    sqlx::query_as::<_, RigaAllenamento>(&format!("{SELEZIONE_ALLENAMENTO} WHERE a.id = ? AND a.utente_id = ?{blocco}"))
        .bind(id)
        .bind(utente_id)
        .fetch_optional(conn)
        .await?
        .ok_or_else(|| ErroreApi::richiesta_non_valida(format!("Allenamento non trovato: {id}")))
}

async fn trova_in_corso(conn: &mut MySqlConnection, utente_id: i64) -> Result<Option<RigaAllenamento>, sqlx::Error> {
    sqlx::query_as::<_, RigaAllenamento>(&format!(
        "{SELEZIONE_ALLENAMENTO} WHERE a.utente_id = ? AND a.stato = 'IN_CORSO' ORDER BY a.data_inizio DESC LIMIT 1"
    ))
    .bind(utente_id)
    .fetch_optional(conn)
    .await
}

struct EsercizioDelGiorno {
    serie: Option<i32>,
    esercizio_id: i64,
    nome: String,
}

async fn esercizio_del_giorno(
    conn: &mut MySqlConnection,
    utente_id: i64,
    allenamento: &RigaAllenamento,
    esercizio_giorno_id: i64,
) -> Risultato<EsercizioDelGiorno> {
    let (giorno_id, serie, esercizio_id, nome) = sqlx::query_as::<_, (i64, Option<i32>, i64, String)>(
        "SELECT eg.giorno_id, eg.serie, e.id, e.nome FROM esercizio_giorno eg \
         JOIN giorno g ON g.id = eg.giorno_id JOIN scheda s ON s.id = g.scheda_id \
         JOIN esercizio e ON e.id = eg.esercizio_id WHERE eg.id = ? AND s.utente_id = ?",
    )
    .bind(esercizio_giorno_id)
    .bind(utente_id)
    .fetch_optional(conn)
    .await?
    .ok_or_else(|| ErroreApi::richiesta_non_valida(format!("EsercizioGiorno non trovato: {esercizio_giorno_id}")))?;
    if giorno_id != allenamento.giorno_id {
        return Err(ErroreApi::richiesta_non_valida("L'esercizio non appartiene al giorno di questo allenamento"));
    }
    Ok(EsercizioDelGiorno { serie, esercizio_id, nome })
}

async fn serie_per_id(conn: &mut MySqlConnection, id: i64) -> Result<SerieDto, sqlx::Error> {
    sqlx::query_as::<_, RigaSerie>(&format!("{SELEZIONE_SERIE} WHERE id = ?"))
        .bind(id)
        .fetch_one(conn)
        .await
        .map(Into::into)
}

async fn trova_serie(conn: &mut MySqlConnection, utente_id: i64, allenamento_id: i64, serie_id: i64) -> Risultato<()> {
    trova(conn, allenamento_id, utente_id, false).await?;
    let appartiene = sqlx::query_scalar::<_, i64>("SELECT allenamento_id FROM serie_eseguita WHERE id = ?")
        .bind(serie_id)
        .fetch_optional(conn)
        .await?
        .ok_or_else(|| ErroreApi::richiesta_non_valida(format!("Serie non trovata: {serie_id}")))?;
    if appartiene != allenamento_id {
        return Err(ErroreApi::richiesta_non_valida("La serie non appartiene a questo allenamento"));
    }
    Ok(())
}

fn controlla_valori(numero_serie: Option<i32>, ripetizioni: Option<i32>, carico: Option<f64>) -> Risultato<()> {
    if numero_serie.is_some_and(|n| !(1..=100).contains(&n)) {
        return Err(ErroreApi::richiesta_non_valida("Numero di serie non valido."));
    }
    if ripetizioni.is_some_and(|r| !(0..=1000).contains(&r)) {
        return Err(ErroreApi::richiesta_non_valida("Le ripetizioni devono essere tra 0 e 1000."));
    }
    if carico.is_some_and(|c| c.is_nan() || !(0.0..=1000.0).contains(&c)) {
        return Err(ErroreApi::richiesta_non_valida("Il carico deve essere tra 0 e 1000 kg."));
    }
    Ok(())
}

fn normalizza_lato(lato: Option<&str>) -> Risultato<Option<String>> {
    let Some(originale) = lato.filter(|l| !l.trim().is_empty()) else {
        return Ok(None);
    };
    match originale.trim().to_uppercase().as_str() {
        l @ ("SX" | "DX") => Ok(Some(l.to_string())),
        _ => Err(ErroreApi::richiesta_non_valida(format!("Lato non valido: {originale}"))),
    }
}

async fn in_corso(State(stato): State<StatoApp>, utente: UtenteAutenticato) -> Risultato<Response> {
    let mut conn = stato.db.acquire().await?;
    Ok(match trova_in_corso(&mut conn, utente.id).await? {
        Some(riga) => Json(dto(&mut conn, riga).await?).into_response(),
        None => ().into_response(),
    })
}

fn codice_valido(codice: &str) -> bool {
    (8..=40).contains(&codice.len()) && codice.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

async fn avvia(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Path(giorno_id): Path<i64>,
    Query(parametri): Query<ParametriAvvio>,
) -> Risultato<Json<AllenamentoDto>> {
    if parametri.codice.as_deref().is_some_and(|c| !codice_valido(c)) {
        return Err(ErroreApi::richiesta_non_valida("Codice dell'allenamento non valido."));
    }
    let mut tx = stato.db.begin().await?;
    sqlx::query("SELECT id FROM utente WHERE id = ? FOR UPDATE").bind(utente.id).execute(&mut *tx).await?;
    let esistente = sqlx::query_scalar::<_, i64>("SELECT id FROM allenamento WHERE utente_id = ? AND codice = ?")
        .bind(utente.id)
        .bind(&parametri.codice)
        .fetch_optional(&mut *tx)
        .await?;
    let id = match esistente {
        Some(id) => id,
        None => {
            if let Some(attuale) = trova_in_corso(&mut tx, utente.id).await?.filter(|_| !parametri.offline) {
                return Err(ErroreApi::richiesta_non_valida(format!(
                    "C'è già un allenamento in corso (id={})",
                    attuale.id
                )));
            }
            trova_giorno(&mut tx, giorno_id, utente.id, false).await?;
            sqlx::query(
                "INSERT INTO allenamento (utente_id, giorno_id, data_inizio, stato, codice) VALUES (?, ?, ?, 'IN_CORSO', ?)",
            )
            .bind(utente.id)
            .bind(giorno_id)
            .bind(avvenuto_il(adesso(), parametri.secondi_fa, None))
            .bind(&parametri.codice)
            .execute(&mut *tx)
            .await?
            .last_insert_id() as i64
        }
    };
    let riga = trova(&mut tx, id, utente.id, false).await?;
    let esito = dto(&mut tx, riga).await?;
    tx.commit().await?;
    Ok(Json(esito))
}

async fn dettaglio(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Path(id): Path<i64>,
) -> Risultato<Json<AllenamentoDto>> {
    let mut conn = stato.db.acquire().await?;
    let riga = trova(&mut conn, id, utente.id, false).await?;
    Ok(Json(dto(&mut conn, riga).await?))
}

async fn serie(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Path(id): Path<i64>,
) -> Risultato<Json<Vec<SerieDto>>> {
    let mut conn = stato.db.acquire().await?;
    trova(&mut conn, id, utente.id, false).await?;
    let serie = sqlx::query_as::<_, RigaSerie>(&format!("{SELEZIONE_SERIE} WHERE allenamento_id = ? ORDER BY id"))
        .bind(id)
        .fetch_all(&mut *conn)
        .await?;
    Ok(Json(serie.into_iter().map(Into::into).collect()))
}

fn avvenuto_il(ora: NaiveDateTime, secondi_fa: Option<i64>, inizio: Option<NaiveDateTime>) -> NaiveDateTime {
    let quando = ora - TimeDelta::seconds(secondi_fa.unwrap_or(0).clamp(0, MAX_RITARDO_SECONDI));
    inizio.map_or(quando, |i| quando.max(i.min(ora)))
}

async fn registra_serie(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Path(id): Path<i64>,
    Json(corpo): Json<NuovaSerie>,
) -> Risultato<Json<SerieRegistrata>> {
    let (Some(esercizio_giorno_id), Some(numero_serie), Some(ripetizioni)) =
        (corpo.esercizio_giorno_id, corpo.numero_serie, corpo.ripetizioni_effettuate)
    else {
        return Err(ErroreApi::richiesta_non_valida("Dati della serie incompleti"));
    };
    controlla_valori(Some(numero_serie), Some(ripetizioni), corpo.carico_effettivo)?;
    let mut tx = stato.db.begin().await?;
    let allenamento = trova(&mut tx, id, utente.id, true).await?;
    let eg = esercizio_del_giorno(&mut tx, utente.id, &allenamento, esercizio_giorno_id).await?;
    let lato = normalizza_lato(corpo.lato.as_deref())?;

    let esistente = sqlx::query_scalar::<_, i64>(
        "SELECT id FROM serie_eseguita WHERE allenamento_id = ? AND esercizio_giorno_id = ? \
         AND numero_serie = ? AND lato <=> ? ORDER BY id LIMIT 1",
    )
    .bind(id)
    .bind(esercizio_giorno_id)
    .bind(numero_serie)
    .bind(&lato)
    .fetch_optional(&mut *tx)
    .await?;
    let serie_id = match esistente {
        Some(serie_id) => serie_id,
        None => sqlx::query(
            "INSERT INTO serie_eseguita (allenamento_id, esercizio_giorno_id, esercizio_id, nome_esercizio, \
             numero_serie, lato, ripetizioni_effettuate, carico_effettivo, timestamp_completamento) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(id)
        .bind(esercizio_giorno_id)
        .bind(eg.esercizio_id)
        .bind(&eg.nome)
        .bind(numero_serie)
        .bind(&lato)
        .bind(ripetizioni)
        .bind(corpo.carico_effettivo)
        .bind(avvenuto_il(adesso(), corpo.secondi_fa, allenamento.data_inizio))
        .execute(&mut *tx)
        .await?
        .last_insert_id() as i64,
    };
    let serie = serie_per_id(&mut tx, serie_id).await?;
    let record = record::della_serie(&mut tx, utente.id, eg.esercizio_id, serie_id).await?;
    tx.commit().await?;
    Ok(Json(SerieRegistrata { serie, record }))
}

async fn modifica_serie(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Path((id, serie_id)): Path<(i64, i64)>,
    Json(corpo): Json<ModificaSerie>,
) -> Risultato<Json<SerieDto>> {
    controlla_valori(None, corpo.ripetizioni_effettuate, corpo.carico_effettivo)?;
    let mut tx = stato.db.begin().await?;
    trova_serie(&mut tx, utente.id, id, serie_id).await?;
    sqlx::query(
        "UPDATE serie_eseguita SET ripetizioni_effettuate = COALESCE(?, ripetizioni_effettuate), \
         carico_effettivo = ? WHERE id = ?",
    )
    .bind(corpo.ripetizioni_effettuate)
    .bind(corpo.carico_effettivo)
    .bind(serie_id)
    .execute(&mut *tx)
    .await?;
    let esito = serie_per_id(&mut tx, serie_id).await?;
    tx.commit().await?;
    Ok(Json(esito))
}

async fn elimina_serie(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Path((id, serie_id)): Path<(i64, i64)>,
) -> Risultato<()> {
    let mut tx = stato.db.begin().await?;
    trova_serie(&mut tx, utente.id, id, serie_id).await?;
    sqlx::query("DELETE FROM serie_eseguita WHERE id = ?").bind(serie_id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

async fn termina(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Path(id): Path<i64>,
    Query(parametri): Query<ParametriFine>,
) -> Risultato<Json<AllenamentoDto>> {
    let mut tx = stato.db.begin().await?;
    let allenamento = trova(&mut tx, id, utente.id, true).await?;
    sqlx::query("UPDATE allenamento SET data_fine = ?, stato = 'COMPLETATO' WHERE id = ?")
        .bind(avvenuto_il(adesso(), parametri.secondi_fa, allenamento.data_inizio))
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let riga = trova(&mut tx, id, utente.id, false).await?;
    let esito = dto(&mut tx, riga).await?;
    tx.commit().await?;
    Ok(Json(esito))
}

async fn elimina(State(stato): State<StatoApp>, utente: UtenteAutenticato, Path(id): Path<i64>) -> Risultato<()> {
    let mut tx = stato.db.begin().await?;
    trova(&mut tx, id, utente.id, true).await?;
    for query in [
        "DELETE FROM serie_eseguita WHERE allenamento_id = ?",
        "DELETE FROM allenamento_serie_extra WHERE allenamento_id = ?",
        "DELETE FROM allenamento WHERE id = ?",
    ] {
        sqlx::query(query).bind(id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}

async fn avvicinamento(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Path(id): Path<i64>,
) -> Risultato<Json<Vec<AvvicinamentoDto>>> {
    let mut conn = stato.db.acquire().await?;
    trova(&mut conn, id, utente.id, false).await?;
    let fatte = sqlx::query_as::<_, AvvicinamentoDto>(
        "SELECT esercizio_giorno_id, indice FROM allenamento_avvicinamento WHERE allenamento_id = ? \
         ORDER BY esercizio_giorno_id, indice",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(Json(fatte))
}

fn controlla_avvicinamento(indice: i32) -> Risultato<()> {
    if !(0..MAX_AVVICINAMENTO).contains(&indice) {
        return Err(ErroreApi::richiesta_non_valida("Serie di avvicinamento non valida."));
    }
    Ok(())
}

async fn segna_avvicinamento(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Path((id, esercizio_giorno_id, indice)): Path<(i64, i64, i32)>,
) -> Risultato<()> {
    controlla_avvicinamento(indice)?;
    let mut tx = stato.db.begin().await?;
    let allenamento = trova(&mut tx, id, utente.id, true).await?;
    esercizio_del_giorno(&mut tx, utente.id, &allenamento, esercizio_giorno_id).await?;
    sqlx::query(
        "INSERT INTO allenamento_avvicinamento (allenamento_id, esercizio_giorno_id, indice) VALUES (?, ?, ?) \
         ON DUPLICATE KEY UPDATE indice = indice",
    )
    .bind(id)
    .bind(esercizio_giorno_id)
    .bind(indice)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

async fn togli_avvicinamento(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Path((id, esercizio_giorno_id, indice)): Path<(i64, i64, i32)>,
) -> Risultato<()> {
    let mut tx = stato.db.begin().await?;
    trova(&mut tx, id, utente.id, true).await?;
    sqlx::query("DELETE FROM allenamento_avvicinamento WHERE allenamento_id = ? AND esercizio_giorno_id = ? AND indice = ?")
        .bind(id)
        .bind(esercizio_giorno_id)
        .bind(indice)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

async fn recenti(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Query(parametri): Query<HashMap<String, String>>,
) -> Risultato<Json<Vec<AllenamentoDto>>> {
    let limite = leggi_limite(parametri.get("limite").map(String::as_str))?;
    let mut conn = stato.db.acquire().await?;
    let righe = sqlx::query_as::<_, RigaAllenamento>(&format!(
        "{SELEZIONE_ALLENAMENTO} WHERE a.utente_id = ? ORDER BY a.data_inizio DESC LIMIT ?"
    ))
    .bind(utente.id)
    .bind(limite)
    .fetch_all(&mut *conn)
    .await?;
    Ok(Json(completa(&mut conn, righe).await?))
}

pub fn leggi_limite(valore: Option<&str>) -> Risultato<i64> {
    match valore.map(str::trim).filter(|v| !v.is_empty()) {
        None => Ok(8),
        Some(v) => match v.parse::<i32>() {
            Ok(n) if n >= 1 => Ok(n as i64),
            _ => Err(ErroreApi::richiesta_non_valida("Valore non valido.")),
        },
    }
}

async fn quantita_extra(conn: &mut MySqlConnection, allenamento_id: i64, eg_id: i64) -> Result<i32, sqlx::Error> {
    Ok(sqlx::query_scalar::<_, Option<i32>>(
        "SELECT quantita FROM allenamento_serie_extra WHERE allenamento_id = ? AND esercizio_giorno_id = ?",
    )
    .bind(allenamento_id)
    .bind(eg_id)
    .fetch_optional(conn)
    .await?
    .flatten()
    .unwrap_or(0))
}

async fn mappa_extra(conn: &mut MySqlConnection, allenamento_id: i64) -> Result<BTreeMap<i64, Option<i32>>, sqlx::Error> {
    Ok(sqlx::query_as::<_, (i64, Option<i32>)>(
        "SELECT esercizio_giorno_id, quantita FROM allenamento_serie_extra WHERE allenamento_id = ?",
    )
    .bind(allenamento_id)
    .fetch_all(conn)
    .await?
    .into_iter()
    .collect())
}

async fn allenamento_in_corso(conn: &mut MySqlConnection, id: i64, utente_id: i64) -> Risultato<RigaAllenamento> {
    let allenamento = trova(conn, id, utente_id, true).await?;
    if allenamento.stato.as_deref() != Some("IN_CORSO") {
        return Err(ErroreApi::richiesta_non_valida("L'allenamento è già terminato."));
    }
    Ok(allenamento)
}

async fn imposta_extra(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Path((id, eg_id)): Path<(i64, i64)>,
    Query(ParametriExtra { quantita }): Query<ParametriExtra>,
) -> Risultato<Json<BTreeMap<i64, Option<i32>>>> {
    let mut tx = stato.db.begin().await?;
    let allenamento = allenamento_in_corso(&mut tx, id, utente.id).await?;
    let eg = esercizio_del_giorno(&mut tx, utente.id, &allenamento, eg_id).await?;
    let previste = eg.serie.unwrap_or(1);
    if !(0..=MAX_SERIE).contains(&quantita) || (quantita > 0 && previste + quantita > MAX_SERIE) {
        return Err(ErroreApi::richiesta_non_valida("Numero di serie aggiuntive non valido."));
    }
    if quantita < quantita_extra(&mut tx, id, eg_id).await? {
        let registrata = sqlx::query(
            "SELECT 1 FROM serie_eseguita WHERE allenamento_id = ? AND esercizio_giorno_id = ? AND numero_serie > ? LIMIT 1",
        )
        .bind(id)
        .bind(eg_id)
        .bind(previste + quantita)
        .fetch_optional(&mut *tx)
        .await?
        .is_some();
        if registrata {
            return Err(ErroreApi::richiesta_non_valida(
                "Questa serie è già stata registrata: annullala prima di toglierla.",
            ));
        }
    }
    if quantita == 0 {
        sqlx::query("DELETE FROM allenamento_serie_extra WHERE allenamento_id = ? AND esercizio_giorno_id = ?")
            .bind(id)
            .bind(eg_id)
            .execute(&mut *tx)
            .await?;
    } else {
        sqlx::query(
            "INSERT INTO allenamento_serie_extra (allenamento_id, esercizio_giorno_id, quantita) VALUES (?, ?, ?) \
             ON DUPLICATE KEY UPDATE quantita = VALUES(quantita)",
        )
        .bind(id)
        .bind(eg_id)
        .bind(quantita)
        .execute(&mut *tx)
        .await?;
    }
    let esito = mappa_extra(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(esito))
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn codice_dell_allenamento() {
        assert!(codice_valido("mj2k3l-a8f9s7d6-x1"));
        for c in ["", "corto", "CON-MAIUSCOLE", "con spazio 1", &"a".repeat(41)] {
            assert!(!codice_valido(c), "{c}");
        }
    }

    #[test]
    fn orario_delle_serie_inviate_in_ritardo() {
        let ora = chrono::NaiveDate::from_ymd_opt(2026, 1, 10).unwrap().and_hms_opt(18, 0, 0).unwrap();
        let inizio = ora - TimeDelta::minutes(30);
        assert_eq!(avvenuto_il(ora, None, Some(inizio)), ora);
        assert_eq!(avvenuto_il(ora, Some(600), Some(inizio)), ora - TimeDelta::minutes(10));
        assert_eq!(avvenuto_il(ora, Some(7200), Some(inizio)), inizio);
        assert_eq!(avvenuto_il(ora, Some(-60), Some(inizio)), ora);
        assert_eq!(avvenuto_il(ora, Some(i64::MAX), None), ora - TimeDelta::days(30));
    }

    #[test]
    fn indice_di_avvicinamento() {
        assert!(controlla_avvicinamento(0).is_ok());
        assert!(controlla_avvicinamento(9).is_ok());
        assert!(controlla_avvicinamento(-1).is_err());
        assert!(controlla_avvicinamento(10).is_err());
    }

    #[test]
    fn valori_della_serie() {
        assert!(controlla_valori(Some(1), Some(0), Some(0.0)).is_ok());
        assert_eq!(controlla_valori(Some(0), None, None).unwrap_err().messaggio, "Numero di serie non valido.");
        assert_eq!(controlla_valori(None, Some(1001), None).unwrap_err().messaggio, "Le ripetizioni devono essere tra 0 e 1000.");
        assert_eq!(controlla_valori(None, None, Some(f64::NAN)).unwrap_err().messaggio, "Il carico deve essere tra 0 e 1000 kg.");
        assert!(controlla_valori(None, None, Some(1000.0)).is_ok());
    }

    #[test]
    fn lato_normalizzato() {
        assert_eq!(normalizza_lato(None).unwrap(), None);
        assert_eq!(normalizza_lato(Some("  ")).unwrap(), None);
        assert_eq!(normalizza_lato(Some(" sx ")).unwrap().as_deref(), Some("SX"));
        assert_eq!(normalizza_lato(Some("centro")).unwrap_err().messaggio, "Lato non valido: centro");
    }

    #[test]
    fn limite_dei_recenti() {
        assert_eq!(leggi_limite(None).unwrap(), 8);
        assert_eq!(leggi_limite(Some("")).unwrap(), 8);
        assert_eq!(leggi_limite(Some("3")).unwrap(), 3);
        assert!(leggi_limite(Some("0")).is_err());
        assert!(leggi_limite(Some("abc")).is_err());
    }
}
