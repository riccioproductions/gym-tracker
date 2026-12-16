use crate::errore::{ErroreApi, Risultato};
use crate::esercizi;
use crate::estrattori::{Json, Path};
use crate::modello::{self, EsercizioGiorno};
use crate::schede::trova_giorno;
use crate::sicurezza::UtenteAutenticato;
use crate::stato::StatoApp;
use crate::validazione::{booleano_presente, decimale, intero, intervallo, lista_interi, lunghezza_massima, testo};
use axum::extract::State;
use axum::routing::{get, post, put};
use axum::Router;
use serde::Deserialize;
use sqlx::MySqlConnection;
use std::collections::HashSet;

pub fn router() -> Router<StatoApp> {
    Router::new()
        .route("/giorni/{id}/esercizi", get(per_giorno))
        .route("/giorni/{id}/esercizi/ordine", put(riordina))
        .route("/giorni/{id}/esercizi/{secondo}", post(crea).delete(elimina))
        .route("/giorni/{id}/esercizi/{secondo}/{terzo}", put(modifica))
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CorpoEsercizioGiorno {
    #[serde(deserialize_with = "intero")]
    pub serie: Option<i32>,
    #[serde(deserialize_with = "intero")]
    pub ripetizioni_target: Option<i32>,
    #[serde(deserialize_with = "intero")]
    pub ripetizioni_max: Option<i32>,
    #[serde(deserialize_with = "decimale")]
    pub carico: Option<f64>,
    #[serde(deserialize_with = "testo")]
    pub note: Option<String>,
    #[serde(deserialize_with = "intero")]
    pub ordine: Option<i32>,
    #[serde(deserialize_with = "booleano_presente")]
    pub unilaterale: Option<Option<bool>>,
    #[serde(deserialize_with = "booleano_presente")]
    pub avvicinamento: Option<Option<bool>>,
}

impl CorpoEsercizioGiorno {
    pub fn valida(&self) -> Risultato<()> {
        intervallo(self.serie, 1, 100, "Le serie devono essere almeno 1.", "Troppe serie.")?;
        intervallo(
            self.ripetizioni_target,
            1,
            1000,
            "Le ripetizioni target devono essere almeno 1.",
            "Ripetizioni target troppo alte.",
        )?;
        intervallo(
            self.ripetizioni_max,
            1,
            1000,
            "Le ripetizioni massime devono essere almeno 1.",
            "Ripetizioni massime troppo alte.",
        )?;
        intervallo(self.carico, 0.0, 1000.0, "Il carico non può essere negativo.", "Carico troppo alto.")?;
        lunghezza_massima(&self.note, 255, "Le note possono avere al massimo 255 caratteri.")?;
        intervallo(self.ordine, 0, 1000, "L'ordine non è valido.", "L'ordine non è valido.")
    }

    fn controlla_range(&self) -> Risultato<()> {
        match (self.ripetizioni_max, self.ripetizioni_target) {
            (Some(max), Some(min)) if max < min => Err(ErroreApi::richiesta_non_valida(
                "Il massimo del range non può essere minore del minimo.",
            )),
            _ => Ok(()),
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct NuovoOrdine {
    #[serde(deserialize_with = "lista_interi")]
    ids: Option<Vec<Option<i64>>>,
}

async fn prossimo_ordine(conn: &mut MySqlConnection, giorno_id: i64) -> Result<i32, sqlx::Error> {
    sqlx::query_scalar::<_, i64>(
        "SELECT CAST(COALESCE(MAX(ordine), 0) + 1 AS SIGNED) FROM esercizio_giorno WHERE giorno_id = ?",
    )
    .bind(giorno_id)
    .fetch_one(conn)
    .await
    .map(|v| v as i32)
}

async fn posizioni(conn: &mut MySqlConnection, giorno_id: i64) -> Result<Vec<(i64, Option<i32>)>, sqlx::Error> {
    sqlx::query_as::<_, (i64, Option<i32>)>(
        "SELECT id, ordine FROM esercizio_giorno WHERE giorno_id = ? ORDER BY COALESCE(ordine, 0), id",
    )
    .bind(giorno_id)
    .fetch_all(conn)
    .await
}

async fn numera(conn: &mut MySqlConnection, ids: impl IntoIterator<Item = i64>) -> Result<(), sqlx::Error> {
    for (i, id) in ids.into_iter().enumerate() {
        sqlx::query("UPDATE esercizio_giorno SET ordine = ? WHERE id = ?")
            .bind(i as i32 + 1)
            .bind(id)
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

async fn normalizza_ordine(conn: &mut MySqlConnection, giorno_id: i64) -> Result<(), sqlx::Error> {
    let attuali = posizioni(conn, giorno_id).await?;
    if attuali.iter().enumerate().all(|(i, (_, ordine))| *ordine == Some(i as i32 + 1)) {
        return Ok(());
    }
    numera(conn, attuali.into_iter().map(|(id, _)| id)).await
}

async fn giorno_di(conn: &mut MySqlConnection, id: i64, utente_id: i64) -> Risultato<i64> {
    sqlx::query_scalar::<_, i64>(
        "SELECT eg.giorno_id FROM esercizio_giorno eg JOIN giorno g ON g.id = eg.giorno_id \
         JOIN scheda s ON s.id = g.scheda_id WHERE eg.id = ? AND s.utente_id = ?",
    )
    .bind(id)
    .bind(utente_id)
    .fetch_optional(conn)
    .await?
    .ok_or_else(|| ErroreApi::richiesta_non_valida(format!("Esercizio del giorno non trovato: {id}")))
}

async fn per_giorno(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Path(giorno_id): Path<i64>,
) -> Risultato<Json<Vec<EsercizioGiorno>>> {
    let mut conn = stato.db.acquire().await?;
    trova_giorno(&mut conn, giorno_id, utente.id, false).await?;
    Ok(Json(modello::esercizi_del_giorno(&mut conn, giorno_id).await?))
}

async fn crea(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Path((giorno_id, esercizio_id)): Path<(i64, i64)>,
    Json(corpo): Json<CorpoEsercizioGiorno>,
) -> Risultato<Json<EsercizioGiorno>> {
    corpo.valida()?;
    let mut tx = stato.db.begin().await?;
    trova_giorno(&mut tx, giorno_id, utente.id, true).await?;
    esercizi::trova(&mut tx, esercizio_id, utente.id).await?;
    corpo.controlla_range()?;
    let ordine = prossimo_ordine(&mut tx, giorno_id).await?;
    let id = sqlx::query(
        "INSERT INTO esercizio_giorno (giorno_id, esercizio_id, serie, ripetizioni_target, ripetizioni_max, \
         carico, note, ordine, unilaterale, avvicinamento) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(giorno_id)
    .bind(esercizio_id)
    .bind(corpo.serie)
    .bind(corpo.ripetizioni_target)
    .bind(corpo.ripetizioni_max)
    .bind(corpo.carico)
    .bind(&corpo.note)
    .bind(ordine)
    .bind(corpo.unilaterale.unwrap_or(Some(false)))
    .bind(corpo.avvicinamento.unwrap_or(Some(false)))
    .execute(&mut *tx)
    .await?
    .last_insert_id() as i64;
    normalizza_ordine(&mut tx, giorno_id).await?;
    let esito = modello::esercizio_giorno(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(esito))
}

async fn modifica(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Path((giorno_id, id, esercizio_id)): Path<(i64, i64, i64)>,
    Json(corpo): Json<CorpoEsercizioGiorno>,
) -> Risultato<Json<EsercizioGiorno>> {
    corpo.valida()?;
    let mut tx = stato.db.begin().await?;
    trova_giorno(&mut tx, giorno_id, utente.id, true).await?;
    esercizi::trova(&mut tx, esercizio_id, utente.id).await?;
    corpo.controlla_range()?;
    let giorno_attuale = giorno_di(&mut tx, id, utente.id).await?;
    let ordine = if giorno_attuale != giorno_id { Some(prossimo_ordine(&mut tx, giorno_id).await?) } else { None };
    sqlx::query(
        "UPDATE esercizio_giorno SET esercizio_id = ?, serie = ?, ripetizioni_target = ?, ripetizioni_max = ?, \
         carico = ?, note = ?, unilaterale = ?, avvicinamento = ?, giorno_id = ?, ordine = COALESCE(?, ordine) \
         WHERE id = ?",
    )
    .bind(esercizio_id)
    .bind(corpo.serie)
    .bind(corpo.ripetizioni_target)
    .bind(corpo.ripetizioni_max)
    .bind(corpo.carico)
    .bind(&corpo.note)
    .bind(corpo.unilaterale.flatten() == Some(true))
    .bind(corpo.avvicinamento.flatten() == Some(true))
    .bind(giorno_id)
    .bind(ordine)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    normalizza_ordine(&mut tx, giorno_id).await?;
    let esito = modello::esercizio_giorno(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(esito))
}

async fn riordina(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Path(giorno_id): Path<i64>,
    Json(corpo): Json<NuovoOrdine>,
) -> Risultato<Json<Vec<EsercizioGiorno>>> {
    let mut tx = stato.db.begin().await?;
    trova_giorno(&mut tx, giorno_id, utente.id, true).await?;
    let attuali: HashSet<Option<i64>> =
        posizioni(&mut tx, giorno_id).await?.into_iter().map(|(id, _)| Some(id)).collect();
    let Some(ids) = corpo.ids.filter(|ids| corpo_valido(ids, &attuali)) else {
        return Err(ErroreApi::richiesta_non_valida(
            "Ordine non valido: l'elenco non coincide con gli esercizi del giorno.",
        ));
    };
    numera(&mut tx, ids.into_iter().flatten()).await?;
    let esito = modello::esercizi_del_giorno(&mut tx, giorno_id).await?;
    tx.commit().await?;
    Ok(Json(esito))
}

fn corpo_valido(ids: &[Option<i64>], attuali: &HashSet<Option<i64>>) -> bool {
    ids.len() == attuali.len() && ids.iter().copied().collect::<HashSet<_>>() == *attuali
}

async fn elimina(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Path((_, id)): Path<(i64, i64)>,
) -> Risultato<()> {
    let mut conn = stato.db.acquire().await?;
    giorno_di(&mut conn, id, utente.id).await?;
    sqlx::query("DELETE FROM esercizio_giorno WHERE id = ?").bind(id).execute(&mut *conn).await?;
    Ok(())
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn riordino_richiede_gli_stessi_id() {
        let attuali: HashSet<Option<i64>> = [Some(1), Some(2), Some(3)].into();
        assert!(corpo_valido(&[Some(3), Some(1), Some(2)], &attuali));
        assert!(!corpo_valido(&[Some(1), Some(2)], &attuali));
        assert!(!corpo_valido(&[Some(1), Some(1), Some(2)], &attuali));
        assert!(!corpo_valido(&[Some(1), Some(2), None], &attuali));
        assert!(!corpo_valido(&[Some(1), Some(2), Some(4)], &attuali));
    }

    #[test]
    fn range_invertito_rifiutato() {
        let corpo = CorpoEsercizioGiorno { ripetizioni_target: Some(10), ripetizioni_max: Some(8), ..Default::default() };
        assert!(corpo.controlla_range().is_err());
        let corpo = CorpoEsercizioGiorno { ripetizioni_target: Some(8), ripetizioni_max: Some(10), ..Default::default() };
        assert!(corpo.controlla_range().is_ok());
    }
}
