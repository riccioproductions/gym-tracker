use crate::errore::Risultato;
use crate::estrattori::Json;
use crate::modello::{adesso, data_ora};
use crate::record;
use crate::sicurezza::UtenteAutenticato;
use crate::stato::StatoApp;
use axum::extract::State;
use axum::routing::get;
use axum::Router;
use chrono::{NaiveDateTime, TimeDelta};
use serde::Serialize;
use sqlx::FromRow;
use std::collections::HashMap;

const GIORNI_RECENTI: i64 = 8;
const CAMPIONI_DURATA: usize = 5;
const MINUTI_PLAUSIBILI: std::ops::RangeInclusive<i64> = 5..=240;

pub fn router() -> Router<StatoApp> {
    Router::new().route("/storico/sintesi", get(sintesi))
}

#[derive(FromRow)]
struct Completato {
    id: i64,
    giorno_id: i64,
    giorno_nome: String,
    data_inizio: NaiveDateTime,
    data_fine: Option<NaiveDateTime>,
}

impl Completato {
    fn minuti(&self) -> Option<i64> {
        self.data_fine.map(|fine| (fine - self.data_inizio).num_minutes())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Ultimo {
    giorno_id: i64,
    nome: String,
    data_inizio: String,
    minuti: Option<i64>,
    serie: i64,
    record: usize,
}

#[derive(Serialize)]
struct Sintesi {
    ultimo: Option<Ultimo>,
    recenti: Vec<String>,
    durate: HashMap<i64, i64>,
}

fn durate_tipiche(completati: &[Completato]) -> HashMap<i64, i64> {
    let mut campioni: HashMap<i64, Vec<i64>> = HashMap::new();
    for c in completati {
        let Some(minuti) = c.minuti().filter(|m| MINUTI_PLAUSIBILI.contains(m)) else { continue };
        let lista = campioni.entry(c.giorno_id).or_default();
        if lista.len() < CAMPIONI_DURATA {
            lista.push(minuti);
        }
    }
    campioni
        .into_iter()
        .map(|(giorno, mut minuti)| {
            minuti.sort_unstable();
            (giorno, minuti[minuti.len() / 2])
        })
        .collect()
}

async fn sintesi(State(stato): State<StatoApp>, utente: UtenteAutenticato) -> Risultato<Json<Sintesi>> {
    let mut conn = stato.db.acquire().await?;
    let completati = sqlx::query_as::<_, Completato>(
        "SELECT a.id, a.giorno_id, g.nome AS giorno_nome, a.data_inizio, a.data_fine \
         FROM allenamento a JOIN giorno g ON g.id = a.giorno_id \
         WHERE a.utente_id = ? AND a.stato = 'COMPLETATO' AND a.data_inizio IS NOT NULL ORDER BY a.data_inizio DESC",
    )
    .bind(utente.id)
    .fetch_all(&mut *conn)
    .await?;
    let ultimo = match completati.first() {
        None => None,
        Some(c) => Some(Ultimo {
            giorno_id: c.giorno_id,
            nome: c.giorno_nome.clone(),
            data_inizio: data_ora::formatta(&c.data_inizio),
            minuti: c.minuti(),
            serie: sqlx::query_scalar(
                "SELECT COUNT(DISTINCT esercizio_giorno_id, numero_serie) FROM serie_eseguita WHERE allenamento_id = ?",
            )
            .bind(c.id)
            .fetch_one(&mut *conn)
            .await?,
            record: record::nell_allenamento(&mut conn, utente.id, c.id).await?,
        }),
    };
    let soglia = adesso() - TimeDelta::days(GIORNI_RECENTI);
    Ok(Json(Sintesi {
        ultimo,
        recenti: completati
            .iter()
            .take_while(|c| c.data_inizio >= soglia)
            .map(|c| data_ora::formatta(&c.data_inizio))
            .collect(),
        durate: durate_tipiche(&completati),
    }))
}

#[cfg(test)]
mod test {
    use super::*;

    fn completato(giorno_id: i64, minuti: i64) -> Completato {
        let data_inizio = chrono::NaiveDate::from_ymd_opt(2026, 1, 10).unwrap().and_hms_opt(18, 0, 0).unwrap();
        Completato {
            id: 1,
            giorno_id,
            giorno_nome: "A".into(),
            data_inizio,
            data_fine: Some(data_inizio + TimeDelta::minutes(minuti)),
        }
    }

    #[test]
    fn durata_tipica_senza_valori_anomali() {
        let durate = durate_tipiche(&[
            completato(1, 60),
            completato(1, 900),
            completato(1, 50),
            completato(1, 1),
            completato(1, 70),
            completato(2, 600),
        ]);
        assert_eq!(durate, HashMap::from([(1, 60)]));
    }

    #[test]
    fn contano_solo_gli_ultimi_allenamenti() {
        let mut lista: Vec<_> = (0..5).map(|_| completato(1, 40)).collect();
        lista.extend((0..9).map(|_| completato(1, 90)));
        assert_eq!(durate_tipiche(&lista)[&1], 40);
    }
}
