use crate::modello::data_ora;
use chrono::NaiveDateTime;
use serde::Serialize;
use sqlx::{FromRow, MySqlConnection};
use std::collections::HashMap;

const MAX_RIPETIZIONI_STIMA: i32 = 12;
const TOLLERANZA: f64 = 0.001;

#[derive(FromRow, Clone, Debug)]
struct Riga {
    id: i64,
    allenamento_id: i64,
    esercizio_giorno_id: i64,
    numero_serie: Option<i32>,
    lato: Option<String>,
    ripetizioni: Option<i32>,
    carico: Option<f64>,
    data: Option<NaiveDateTime>,
}

#[derive(Clone, Debug, PartialEq)]
struct Prova {
    ids: Vec<i64>,
    allenamento_id: i64,
    ripetizioni: i32,
    carico: f64,
    data: Option<NaiveDateTime>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct NuovoRecord {
    tipo: &'static str,
    valore: f64,
    precedente: f64,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Primato {
    carico: f64,
    ripetizioni: i32,
    #[serde(serialize_with = "data_ora::serialize")]
    data: Option<NaiveDateTime>,
    massimale: Option<f64>,
}

fn stima(carico: f64, ripetizioni: i32) -> Option<f64> {
    match ripetizioni {
        _ if carico <= 0.0 => None,
        1 => Some(carico),
        2..=MAX_RIPETIZIONI_STIMA => Some(carico * (1.0 + ripetizioni as f64 / 30.0)),
        _ => None,
    }
}

fn arrotonda(valore: f64) -> f64 {
    (valore * 10.0).round() / 10.0
}

pub fn massimale(serie: impl IntoIterator<Item = (Option<f64>, Option<i32>)>) -> Option<f64> {
    serie.into_iter().filter_map(|(c, r)| stima(c?, r?)).reduce(f64::max).map(arrotonda)
}

fn prove(righe: &[Riga]) -> Vec<Prova> {
    let mut esito = Vec::new();
    let mut lati: HashMap<(i64, i64, Option<i32>), Prova> = HashMap::new();
    for r in righe {
        let prova = Prova {
            ids: vec![r.id],
            allenamento_id: r.allenamento_id,
            ripetizioni: r.ripetizioni.unwrap_or(0),
            carico: r.carico.unwrap_or(0.0),
            data: r.data,
        };
        if r.lato.as_deref().is_none_or(|l| l.trim().is_empty()) {
            esito.push(prova);
            continue;
        }
        let chiave = (r.allenamento_id, r.esercizio_giorno_id, r.numero_serie);
        match lati.remove(&chiave) {
            None => {
                lati.insert(chiave, prova);
            }
            Some(altra) => esito.push(Prova {
                ids: vec![altra.ids[0], r.id],
                ripetizioni: altra.ripetizioni.min(prova.ripetizioni),
                carico: altra.carico.min(prova.carico),
                ..prova
            }),
        }
    }
    esito.retain(|p| p.ripetizioni > 0 && p.carico > 0.0);
    esito
}

fn confronta(prove: &[Prova], serie_id: i64) -> Option<NuovoRecord> {
    let nuova = prove.iter().find(|p| p.ids.contains(&serie_id))?;
    if prove.iter().all(|p| p.allenamento_id == nuova.allenamento_id) {
        return None;
    }
    let altre = || prove.iter().filter(|p| !p.ids.contains(&serie_id));
    let carico = altre().map(|p| p.carico).reduce(f64::max)?;
    if nuova.carico > carico + TOLLERANZA {
        return Some(NuovoRecord { tipo: "carico", valore: nuova.carico, precedente: carico });
    }
    let attuale = stima(nuova.carico, nuova.ripetizioni)?;
    let precedente = altre().filter_map(|p| stima(p.carico, p.ripetizioni)).reduce(f64::max)?;
    (arrotonda(attuale) > arrotonda(precedente)).then(|| NuovoRecord {
        tipo: "massimale",
        valore: arrotonda(attuale),
        precedente: arrotonda(precedente),
    })
}

fn migliore(prove: &[Prova]) -> Option<Primato> {
    let mut scelta = prove.first()?;
    for p in prove {
        if (p.carico, p.ripetizioni) > (scelta.carico, scelta.ripetizioni) {
            scelta = p;
        }
    }
    Some(Primato {
        carico: scelta.carico,
        ripetizioni: scelta.ripetizioni,
        data: scelta.data,
        massimale: massimale(prove.iter().map(|p| (Some(p.carico), Some(p.ripetizioni)))),
    })
}

fn batte_i_precedenti(prove: &[Prova], allenamento_id: i64) -> bool {
    let (nuove, altre): (Vec<&Prova>, Vec<&Prova>) = prove.iter().partition(|p| p.allenamento_id == allenamento_id);
    let carico = |lista: &[&Prova]| lista.iter().map(|p| p.carico).reduce(f64::max);
    let stimato = |lista: &[&Prova]| massimale(lista.iter().map(|p| (Some(p.carico), Some(p.ripetizioni))));
    let supera = |nuovo: Option<f64>, vecchio: Option<f64>| matches!((nuovo, vecchio), (Some(n), Some(v)) if n > v + TOLLERANZA);
    supera(carico(&nuove), carico(&altre)) || supera(stimato(&nuove), stimato(&altre))
}

pub async fn nell_allenamento(
    conn: &mut MySqlConnection,
    utente_id: i64,
    allenamento_id: i64,
) -> Result<usize, sqlx::Error> {
    let esercizi = sqlx::query_scalar::<_, i64>(
        "SELECT DISTINCT COALESCE(s.esercizio_id, eg.esercizio_id) FROM serie_eseguita s \
         JOIN esercizio_giorno eg ON eg.id = s.esercizio_giorno_id WHERE s.allenamento_id = ?",
    )
    .bind(allenamento_id)
    .fetch_all(&mut *conn)
    .await?;
    let mut totale = 0;
    for esercizio in esercizi {
        let prove = prove(&righe(conn, utente_id, esercizio).await?);
        totale += usize::from(batte_i_precedenti(&prove, allenamento_id));
    }
    Ok(totale)
}

async fn righe(conn: &mut MySqlConnection, utente_id: i64, esercizio_id: i64) -> Result<Vec<Riga>, sqlx::Error> {
    sqlx::query_as::<_, Riga>(
        "SELECT s.id, s.allenamento_id, s.esercizio_giorno_id, s.numero_serie, s.lato, \
         s.ripetizioni_effettuate AS ripetizioni, s.carico_effettivo AS carico, a.data_inizio AS data \
         FROM serie_eseguita s JOIN allenamento a ON a.id = s.allenamento_id \
         JOIN esercizio_giorno eg ON eg.id = s.esercizio_giorno_id \
         WHERE a.utente_id = ? AND COALESCE(s.esercizio_id, eg.esercizio_id) = ? ORDER BY a.data_inizio, s.id",
    )
    .bind(utente_id)
    .bind(esercizio_id)
    .fetch_all(conn)
    .await
}

pub async fn della_serie(
    conn: &mut MySqlConnection,
    utente_id: i64,
    esercizio_id: i64,
    serie_id: i64,
) -> Result<Option<NuovoRecord>, sqlx::Error> {
    Ok(confronta(&prove(&righe(conn, utente_id, esercizio_id).await?), serie_id))
}

pub async fn dell_esercizio(
    conn: &mut MySqlConnection,
    utente_id: i64,
    esercizio_id: i64,
) -> Result<Option<Primato>, sqlx::Error> {
    Ok(migliore(&prove(&righe(conn, utente_id, esercizio_id).await?)))
}

#[cfg(test)]
mod test {
    use super::*;

    fn riga(id: i64, allenamento_id: i64, lato: Option<&str>, ripetizioni: i32, carico: f64) -> Riga {
        Riga {
            id,
            allenamento_id,
            esercizio_giorno_id: 1,
            numero_serie: Some(1),
            lato: lato.map(str::to_owned),
            ripetizioni: Some(ripetizioni),
            carico: Some(carico),
            data: None,
        }
    }

    fn esito(righe: &[Riga]) -> Option<(&'static str, f64, f64)> {
        confronta(&prove(righe), righe.last().unwrap().id).map(|r| (r.tipo, r.valore, r.precedente))
    }

    #[test]
    fn la_prima_volta_non_e_un_record() {
        assert_eq!(esito(&[riga(1, 1, None, 8, 60.0)]), None);
        assert_eq!(esito(&[riga(1, 1, None, 8, 60.0), riga(2, 1, None, 8, 70.0)]), None);
    }

    #[test]
    fn record_di_carico_e_di_massimale() {
        let prima = riga(1, 1, None, 8, 60.0);
        assert_eq!(esito(&[prima.clone(), riga(2, 2, None, 1, 62.5)]), Some(("carico", 62.5, 60.0)));
        assert_eq!(esito(&[prima.clone(), riga(2, 2, None, 9, 60.0)]), Some(("massimale", 78.0, 76.0)));
        assert_eq!(esito(&[prima.clone(), riga(2, 2, None, 8, 60.0)]), None);
        assert_eq!(esito(&[prima.clone(), riga(2, 2, None, 20, 60.0)]), None);
        assert_eq!(esito(&[prima, riga(2, 2, None, 0, 100.0)]), None);
    }

    #[test]
    fn un_record_si_segnala_una_volta_sola() {
        let serie = [riga(1, 1, None, 8, 60.0), riga(2, 2, None, 8, 62.5), riga(3, 2, None, 8, 62.5)];
        assert_eq!(esito(&serie[..2]), Some(("carico", 62.5, 60.0)));
        assert_eq!(esito(&serie), None);
    }

    #[test]
    fn negli_unilaterali_conta_il_lato_debole() {
        let prima = [riga(1, 1, Some("SX"), 8, 20.0), riga(2, 1, Some("DX"), 8, 20.0)];
        let mut serie = prima.to_vec();
        serie.push(riga(3, 2, Some("SX"), 8, 24.0));
        assert_eq!(esito(&serie), None);
        serie.push(riga(4, 2, Some("DX"), 8, 22.0));
        assert_eq!(esito(&serie), Some(("carico", 22.0, 20.0)));
    }

    #[test]
    fn primato_dell_esercizio() {
        let serie = [riga(1, 1, None, 8, 60.0), riga(2, 2, None, 2, 70.0), riga(3, 3, None, 3, 70.0)];
        let p = migliore(&prove(&serie)).unwrap();
        assert_eq!((p.carico, p.ripetizioni, p.massimale), (70.0, 3, Some(77.0)));
        assert_eq!(migliore(&prove(&[riga(1, 1, None, 10, 0.0)])), None);
    }

    #[test]
    fn record_di_un_intero_allenamento() {
        let serie = [riga(1, 1, None, 8, 60.0), riga(2, 2, None, 8, 62.5), riga(3, 2, None, 8, 62.5), riga(4, 3, None, 8, 62.5)];
        assert!(batte_i_precedenti(&prove(&serie[..3]), 2));
        assert!(!batte_i_precedenti(&prove(&serie), 3));
        assert!(!batte_i_precedenti(&prove(&serie[..1]), 1));
    }

    #[test]
    fn stima_del_massimale() {
        assert_eq!(massimale([(Some(100.0), Some(1))]), Some(100.0));
        assert_eq!(massimale([(Some(60.0), Some(10)), (Some(70.0), Some(3)), (None, Some(5))]), Some(80.0));
        assert_eq!(massimale([(Some(60.0), Some(13)), (Some(0.0), Some(5))]), None);
    }
}
