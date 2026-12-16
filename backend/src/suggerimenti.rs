use crate::allenamenti;
use crate::errore::{ErroreApi, Risultato};
use crate::estrattori::{Json, Path, Query};
use crate::sicurezza::UtenteAutenticato;
use crate::stato::StatoApp;
use crate::storico::{compatta, serie_di, RigaSerie};
use axum::extract::State;
use axum::routing::{get, post};
use axum::Router;
use serde::Serialize;
use sqlx::{FromRow, MySqlConnection};
use std::collections::{BTreeMap, HashMap};

const CARICO_MAX: f64 = 1000.0;

pub fn router() -> Router<StatoApp> {
    Router::new()
        .route("/suggerimenti/{id}", get(suggerimenti))
        .route("/suggerimenti/{id}/applica", post(applica))
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Suggerimento {
    esercizio_giorno_id: i64,
    nome: String,
    tipo: &'static str,
    nuovo_carico: Option<f64>,
    testo: String,
}

#[derive(FromRow)]
struct Slot {
    id: i64,
    nome: String,
    serie: Option<i32>,
    ripetizioni_target: Option<i32>,
    ripetizioni_max: Option<i32>,
}

fn leggi_incremento(valore: Option<&str>) -> Risultato<f64> {
    let incremento = match valore.map(str::trim).filter(|v| !v.is_empty()) {
        None => 2.0,
        Some(v) => v.parse::<f64>().map_err(|_| ErroreApi::richiesta_non_valida("Valore non valido."))?,
    };
    if incremento.is_nan() || incremento <= 0.0 || incremento > 20.0 {
        return Err(ErroreApi::richiesta_non_valida("Incremento del carico non valido."));
    }
    Ok(incremento)
}

fn nuovo_carico(base: Option<f64>, delta: f64) -> Option<f64> {
    let n = ((base? + delta) * 100.0 + 0.5).floor() / 100.0;
    Some(n.max(0.0).min(CARICO_MAX))
}

fn fmt(n: f64) -> String {
    let testo = format!("{n}");
    let testo = if testo.contains('.') { testo.trim_end_matches('0').trim_end_matches('.') } else { &testo };
    testo.replace('.', ",")
}

fn per_slot(slot: &Slot, serie: &[RigaSerie], incremento: f64) -> Option<Suggerimento> {
    let (min, max) = match (slot.ripetizioni_target, slot.ripetizioni_max) {
        (Some(min), Some(max)) if min != 0 && max != 0 => (min, max),
        _ => return None,
    };
    let mie: Vec<RigaSerie> = serie.iter().filter(|s| s.esercizio_giorno_id == slot.id).cloned().collect();
    let fatte = compatta(&mie);
    if fatte.is_empty() {
        return None;
    }
    let ripetizioni: Vec<i32> = fatte.iter().map(|s| s.ripetizioni_effettuate.unwrap_or(0)).collect();
    let base = fatte.iter().filter_map(|s| s.carico_effettivo).reduce(f64::max);

    let (tipo, n, testo) = if ripetizioni.iter().any(|&r| r < min) {
        let n = nuovo_carico(base, -incremento);
        let consiglio = match n {
            None => "Abbassa il carico.".to_owned(),
            Some(n) => format!("Prova {} kg (−{}kg).", fmt(n), fmt(incremento)),
        };
        ("giu", n, format!("Eseguite serie sotto le {min} rip. {consiglio}"))
    } else if fatte.len() as i64 >= slot.serie.unwrap_or(1) as i64 && ripetizioni.iter().all(|&r| r >= max) {
        let n = nuovo_carico(base, incremento);
        let consiglio = match n {
            None => "Aumenta il carico.".to_owned(),
            Some(n) => format!("Prova {} kg (+{}kg).", fmt(n), fmt(incremento)),
        };
        ("su", n, format!("Raggiunte {max} rip in tutte le serie. {consiglio}"))
    } else {
        return None;
    };
    Some(Suggerimento { esercizio_giorno_id: slot.id, nome: slot.nome.clone(), tipo, nuovo_carico: n, testo })
}

async fn calcola(
    conn: &mut MySqlConnection,
    utente_id: i64,
    allenamento_id: i64,
    incremento: f64,
) -> Risultato<Vec<Suggerimento>> {
    let allenamento = allenamenti::trova(conn, allenamento_id, utente_id, false).await?;
    let slot = sqlx::query_as::<_, Slot>(
        "SELECT eg.id, e.nome, eg.serie, eg.ripetizioni_target, eg.ripetizioni_max FROM esercizio_giorno eg \
         JOIN esercizio e ON e.id = eg.esercizio_id WHERE eg.giorno_id = ? ORDER BY COALESCE(eg.ordine, 0), eg.id",
    )
    .bind(allenamento.giorno_id)
    .fetch_all(&mut *conn)
    .await?;
    let serie = serie_di(conn, allenamento_id).await?;
    Ok(slot.iter().filter_map(|s| per_slot(s, &serie, incremento)).collect())
}

async fn suggerimenti(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Path(id): Path<i64>,
    Query(parametri): Query<HashMap<String, String>>,
) -> Risultato<Json<Vec<Suggerimento>>> {
    let incremento = leggi_incremento(parametri.get("incremento").map(String::as_str))?;
    let mut conn = stato.db.acquire().await?;
    Ok(Json(calcola(&mut conn, utente.id, id, incremento).await?))
}

async fn applica(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Path(id): Path<i64>,
    Query(parametri): Query<HashMap<String, String>>,
) -> Risultato<Json<BTreeMap<&'static str, i32>>> {
    let incremento = leggi_incremento(parametri.get("incremento").map(String::as_str))?;
    let mut tx = stato.db.begin().await?;
    let mut aggiornati = 0;
    for s in calcola(&mut tx, utente.id, id, incremento).await? {
        let Some(carico) = s.nuovo_carico else { continue };
        sqlx::query(
            "UPDATE esercizio_giorno eg JOIN giorno g ON g.id = eg.giorno_id JOIN scheda sc ON sc.id = g.scheda_id \
             SET eg.carico = ? WHERE eg.id = ? AND sc.utente_id = ?",
        )
        .bind(carico)
        .bind(s.esercizio_giorno_id)
        .bind(utente.id)
        .execute(&mut *tx)
        .await?;
        aggiornati += 1;
    }
    tx.commit().await?;
    Ok(Json(BTreeMap::from([("aggiornati", aggiornati)])))
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::storico::test::riga;

    fn slot(serie: Option<i32>, min: Option<i32>, max: Option<i32>) -> Slot {
        Slot { id: 7, nome: "Panca".into(), serie, ripetizioni_target: min, ripetizioni_max: max }
    }

    #[test]
    fn formato_come_bigdecimal() {
        assert_eq!(fmt(62.5), "62,5");
        assert_eq!(fmt(62.0), "62");
        assert_eq!(fmt(0.0), "0");
        assert_eq!(fmt(2.25), "2,25");
        assert_eq!(fmt(100.0), "100");
        assert_eq!(fmt(0.0001), "0,0001");
    }

    #[test]
    fn carico_arrotondato_e_limitato() {
        assert_eq!(nuovo_carico(Some(60.0), 2.5), Some(62.5));
        assert_eq!(nuovo_carico(Some(1.0), -2.0), Some(0.0));
        assert_eq!(nuovo_carico(Some(999.0), 2.0), Some(1000.0));
        assert_eq!(nuovo_carico(Some(10.004), 0.002), Some(10.01));
        assert_eq!(nuovo_carico(None, 2.0), None);
    }

    #[test]
    fn incremento_valido() {
        assert_eq!(leggi_incremento(None).unwrap(), 2.0);
        assert_eq!(leggi_incremento(Some("")).unwrap(), 2.0);
        assert_eq!(leggi_incremento(Some("2.5")).unwrap(), 2.5);
        assert_eq!(leggi_incremento(Some("0")).unwrap_err().messaggio, "Incremento del carico non valido.");
        assert_eq!(leggi_incremento(Some("21")).unwrap_err().messaggio, "Incremento del carico non valido.");
        assert_eq!(leggi_incremento(Some("NaN")).unwrap_err().messaggio, "Incremento del carico non valido.");
        assert_eq!(leggi_incremento(Some("abc")).unwrap_err().messaggio, "Valore non valido.");
    }

    #[test]
    fn suggerimenti_su_e_giu() {
        let serie = vec![
            riga(1, 7, 1, None, Some(12), Some(60.0)),
            riga(2, 7, 2, None, Some(12), Some(62.5)),
        ];
        let su = per_slot(&slot(Some(2), Some(8), Some(12)), &serie, 2.0).unwrap();
        assert_eq!(su.tipo, "su");
        assert_eq!(su.nuovo_carico, Some(64.5));
        assert_eq!(su.testo, "Raggiunte 12 rip in tutte le serie. Prova 64,5 kg (+2kg).");
        assert!(per_slot(&slot(Some(3), Some(8), Some(12)), &serie, 2.0).is_none());
        assert!(per_slot(&slot(Some(2), Some(0), Some(12)), &serie, 2.0).is_none());

        let giu = per_slot(&slot(Some(3), Some(13), Some(15)), &serie, 2.5).unwrap();
        assert_eq!(giu.testo, "Eseguite serie sotto le 13 rip. Prova 60 kg (−2,5kg).");

        let senza_carico = vec![riga(1, 7, 1, Some("SX"), Some(5), None), riga(2, 7, 1, Some("DX"), Some(9), None)];
        let giu = per_slot(&slot(Some(1), Some(8), Some(12)), &senza_carico, 2.0).unwrap();
        assert_eq!(giu.nuovo_carico, None);
        assert_eq!(giu.testo, "Eseguite serie sotto le 8 rip. Abbassa il carico.");
    }
}
