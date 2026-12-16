use chrono::NaiveDate;
use serde::Serialize;
use sqlx::{FromRow, MySql, MySqlConnection, QueryBuilder};
use std::collections::HashMap;

#[derive(Serialize, FromRow, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Esercizio {
    pub id: i64,
    pub nome: String,
    pub gruppo_muscolare: Option<String>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct EsercizioGiorno {
    pub id: i64,
    pub esercizio: Esercizio,
    pub serie: Option<i32>,
    pub ripetizioni_target: Option<i32>,
    pub ripetizioni_max: Option<i32>,
    pub carico: Option<f64>,
    pub note: Option<String>,
    pub ordine: Option<i32>,
    pub unilaterale: Option<bool>,
    pub avvicinamento: Option<bool>,
}

#[derive(Serialize, Clone)]
pub struct Giorno {
    pub id: i64,
    pub nome: String,
    pub ordine: Option<i32>,
    pub esercizi: Vec<EsercizioGiorno>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Scheda {
    pub id: i64,
    pub nome: String,
    pub descrizione: Option<String>,
    pub data_creazione: Option<NaiveDate>,
    pub giorni: Vec<Giorno>,
}

#[derive(FromRow)]
pub struct RigaScheda {
    pub id: i64,
    pub nome: String,
    pub descrizione: Option<String>,
    pub data_creazione: Option<NaiveDate>,
}

#[derive(FromRow)]
struct RigaGiorno {
    id: i64,
    scheda_id: i64,
    nome: String,
    ordine: Option<i32>,
}

#[derive(FromRow)]
struct RigaEsercizioGiorno {
    id: i64,
    giorno_id: i64,
    serie: Option<i32>,
    ripetizioni_target: Option<i32>,
    ripetizioni_max: Option<i32>,
    carico: Option<f64>,
    note: Option<String>,
    ordine: Option<i32>,
    unilaterale: Option<i64>,
    avvicinamento: Option<i64>,
    esercizio_id: i64,
    esercizio_nome: String,
    esercizio_gruppo: Option<String>,
}

impl From<RigaEsercizioGiorno> for EsercizioGiorno {
    fn from(r: RigaEsercizioGiorno) -> Self {
        Self {
            id: r.id,
            esercizio: Esercizio { id: r.esercizio_id, nome: r.esercizio_nome, gruppo_muscolare: r.esercizio_gruppo },
            serie: r.serie,
            ripetizioni_target: r.ripetizioni_target,
            ripetizioni_max: r.ripetizioni_max,
            carico: r.carico,
            note: r.note,
            ordine: r.ordine,
            unilaterale: r.unilaterale.map(|v| v != 0),
            avvicinamento: r.avvicinamento.map(|v| v != 0),
        }
    }
}

#[derive(Clone, Copy)]
pub enum Ordinamento {
    Posizione,
    Inserimento,
}

impl Ordinamento {
    fn sql(self, alias: &str) -> String {
        match self {
            Self::Posizione => format!(" ORDER BY COALESCE({alias}.ordine, 0), {alias}.id"),
            Self::Inserimento => format!(" ORDER BY {alias}.id"),
        }
    }
}

const SELEZIONE_ESERCIZI_GIORNO: &str = "SELECT eg.id, eg.giorno_id, eg.serie, eg.ripetizioni_target, \
     eg.ripetizioni_max, eg.carico, eg.note, eg.ordine, \
     CAST(eg.unilaterale AS SIGNED) AS unilaterale, CAST(eg.avvicinamento AS SIGNED) AS avvicinamento, \
     e.id AS esercizio_id, e.nome AS esercizio_nome, e.gruppo_muscolare AS esercizio_gruppo \
     FROM esercizio_giorno eg JOIN esercizio e ON e.id = eg.esercizio_id";

fn filtro_in<'a>(qb: &mut QueryBuilder<'a, MySql>, colonna: &str, ids: &'a [i64]) {
    qb.push(format!(" WHERE {colonna} IN ("));
    let mut separati = qb.separated(", ");
    for id in ids {
        separati.push_bind(*id);
    }
    separati.push_unseparated(")");
}

pub async fn esercizi_dei_giorni(
    conn: &mut MySqlConnection,
    giorni: &[i64],
    ordinamento: Ordinamento,
) -> Result<HashMap<i64, Vec<EsercizioGiorno>>, sqlx::Error> {
    let mut esito: HashMap<i64, Vec<EsercizioGiorno>> = HashMap::new();
    if giorni.is_empty() {
        return Ok(esito);
    }
    let mut qb = QueryBuilder::new(SELEZIONE_ESERCIZI_GIORNO);
    filtro_in(&mut qb, "eg.giorno_id", giorni);
    qb.push(ordinamento.sql("eg"));
    for riga in qb.build_query_as::<RigaEsercizioGiorno>().fetch_all(&mut *conn).await? {
        esito.entry(riga.giorno_id).or_default().push(riga.into());
    }
    Ok(esito)
}

pub async fn esercizi_del_giorno(
    conn: &mut MySqlConnection,
    giorno_id: i64,
) -> Result<Vec<EsercizioGiorno>, sqlx::Error> {
    Ok(esercizi_dei_giorni(conn, &[giorno_id], Ordinamento::Posizione)
        .await?
        .remove(&giorno_id)
        .unwrap_or_default())
}

pub async fn esercizio_giorno(conn: &mut MySqlConnection, id: i64) -> Result<EsercizioGiorno, sqlx::Error> {
    sqlx::query_as::<_, RigaEsercizioGiorno>(&format!("{SELEZIONE_ESERCIZI_GIORNO} WHERE eg.id = ?"))
        .bind(id)
        .fetch_one(conn)
        .await
        .map(Into::into)
}

pub async fn giorni_delle_schede(
    conn: &mut MySqlConnection,
    schede: &[i64],
    ordinamento: Ordinamento,
) -> Result<Vec<(i64, Giorno)>, sqlx::Error> {
    if schede.is_empty() {
        return Ok(Vec::new());
    }
    let mut qb = QueryBuilder::new("SELECT g.id, g.scheda_id, g.nome, g.ordine FROM giorno g");
    filtro_in(&mut qb, "g.scheda_id", schede);
    qb.push(ordinamento.sql("g"));
    let righe = qb.build_query_as::<RigaGiorno>().fetch_all(&mut *conn).await?;
    let ids: Vec<i64> = righe.iter().map(|g| g.id).collect();
    let mut esercizi = esercizi_dei_giorni(conn, &ids, Ordinamento::Inserimento).await?;
    Ok(righe
        .into_iter()
        .map(|g| {
            let giorno = Giorno {
                id: g.id,
                esercizi: esercizi.remove(&g.id).unwrap_or_default(),
                nome: g.nome,
                ordine: g.ordine,
            };
            (g.scheda_id, giorno)
        })
        .collect())
}

pub async fn giorno(conn: &mut MySqlConnection, id: i64) -> Result<Giorno, sqlx::Error> {
    let riga = sqlx::query_as::<_, RigaGiorno>("SELECT id, scheda_id, nome, ordine FROM giorno WHERE id = ?")
        .bind(id)
        .fetch_one(&mut *conn)
        .await?;
    let esercizi = esercizi_dei_giorni(conn, &[id], Ordinamento::Inserimento).await?.remove(&id).unwrap_or_default();
    Ok(Giorno { id: riga.id, nome: riga.nome, ordine: riga.ordine, esercizi })
}

pub async fn giorni_degli_allenamenti(
    conn: &mut MySqlConnection,
    utente_id: i64,
) -> Result<HashMap<i64, Giorno>, sqlx::Error> {
    let righe = sqlx::query_as::<_, RigaGiorno>(
        "SELECT id, scheda_id, nome, ordine FROM giorno WHERE id IN (SELECT giorno_id FROM allenamento WHERE utente_id = ?)",
    )
    .bind(utente_id)
    .fetch_all(&mut *conn)
    .await?;
    let ids: Vec<i64> = righe.iter().map(|g| g.id).collect();
    let mut esercizi = esercizi_dei_giorni(conn, &ids, Ordinamento::Inserimento).await?;
    Ok(righe
        .into_iter()
        .map(|g| {
            let esercizi = esercizi.remove(&g.id).unwrap_or_default();
            (g.id, Giorno { id: g.id, nome: g.nome, ordine: g.ordine, esercizi })
        })
        .collect())
}

pub async fn esercizi_giorno_delle_serie(
    conn: &mut MySqlConnection,
    utente_id: i64,
) -> Result<HashMap<i64, EsercizioGiorno>, sqlx::Error> {
    Ok(sqlx::query_as::<_, RigaEsercizioGiorno>(&format!(
        "{SELEZIONE_ESERCIZI_GIORNO} WHERE eg.id IN (SELECT s.esercizio_giorno_id FROM serie_eseguita s \
         JOIN allenamento a ON a.id = s.allenamento_id WHERE a.utente_id = ?)"
    ))
    .bind(utente_id)
    .fetch_all(conn)
    .await?
    .into_iter()
    .map(|r| (r.id, r.into()))
    .collect())
}

pub async fn schede_complete(conn: &mut MySqlConnection, righe: Vec<RigaScheda>) -> Result<Vec<Scheda>, sqlx::Error> {
    let ids: Vec<i64> = righe.iter().map(|s| s.id).collect();
    let mut giorni: HashMap<i64, Vec<Giorno>> = HashMap::new();
    for (scheda_id, giorno) in giorni_delle_schede(conn, &ids, Ordinamento::Inserimento).await? {
        giorni.entry(scheda_id).or_default().push(giorno);
    }
    Ok(righe
        .into_iter()
        .map(|s| Scheda {
            giorni: giorni.remove(&s.id).unwrap_or_default(),
            id: s.id,
            nome: s.nome,
            descrizione: s.descrizione,
            data_creazione: s.data_creazione,
        })
        .collect())
}

pub fn numero_semplice(n: f64) -> String {
    let testo = format!("{}", n + 0.0);
    if testo.contains('.') {
        testo.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        testo
    }
}

pub fn adesso() -> chrono::NaiveDateTime {
    use chrono::SubsecRound;
    chrono::Local::now().naive_local().trunc_subsecs(6)
}

pub mod data_ora {
    use chrono::{NaiveDateTime, Timelike};
    use serde::Serializer;

    pub fn formatta(valore: &NaiveDateTime) -> String {
        let base = valore.format("%Y-%m-%dT%H:%M:%S").to_string();
        match valore.nanosecond() % 1_000_000_000 {
            0 => base,
            nano => format!("{base}.{}", format!("{nano:09}").trim_end_matches('0')),
        }
    }

    pub fn come_java(valore: &NaiveDateTime) -> String {
        let base = valore.format("%Y-%m-%dT%H:%M").to_string();
        let nano = valore.nanosecond() % 1_000_000_000;
        if valore.second() == 0 && nano == 0 {
            return base;
        }
        let secondi = format!("{base}:{:02}", valore.second());
        match nano {
            0 => secondi,
            n if n % 1_000_000 == 0 => format!("{secondi}.{:03}", n / 1_000_000),
            n if n % 1_000 == 0 => format!("{secondi}.{:06}", n / 1_000),
            n => format!("{secondi}.{n:09}"),
        }
    }

    pub fn serialize<S: Serializer>(valore: &Option<NaiveDateTime>, s: S) -> Result<S::Ok, S::Error> {
        match valore {
            Some(v) => s.serialize_str(&formatta(v)),
            None => s.serialize_none(),
        }
    }

    #[cfg(test)]
    mod test {
        use super::*;
        use chrono::NaiveDate;

        fn alle(micro: u32) -> NaiveDateTime {
            NaiveDate::from_ymd_opt(2026, 12, 16).unwrap().and_hms_micro_opt(15, 20, 0, micro).unwrap()
        }

        #[test]
        fn come_iso_local_date_time() {
            assert_eq!(formatta(&alle(0)), "2026-12-16T15:20:00");
            assert_eq!(formatta(&alle(120_000)), "2026-12-16T15:20:00.12");
            assert_eq!(formatta(&alle(123_456)), "2026-12-16T15:20:00.123456");
            assert_eq!(formatta(&alle(1)), "2026-12-16T15:20:00.000001");
        }

        #[test]
        fn come_local_date_time_to_string() {
            assert_eq!(come_java(&alle(0)), "2026-12-16T15:20");
            assert_eq!(come_java(&alle(120_000)), "2026-12-16T15:20:00.120");
            assert_eq!(come_java(&alle(123_450)), "2026-12-16T15:20:00.123450");
            let con_secondi = NaiveDate::from_ymd_opt(2026, 12, 16).unwrap().and_hms_opt(15, 20, 7).unwrap();
            assert_eq!(come_java(&con_secondi), "2026-12-16T15:20:07");
        }
    }
}
