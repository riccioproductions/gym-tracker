use crate::allenamenti::{self, RigaAllenamento, SELEZIONE_ALLENAMENTO};
use crate::errore::{ErroreApi, Risultato};
use crate::estrattori::{Json, Path, Query};
use crate::modello::data_ora;
use crate::record::{self, Primato};
use crate::sicurezza::UtenteAutenticato;
use crate::stato::StatoApp;
use axum::extract::State;
use axum::routing::get;
use axum::Router;
use chrono::NaiveDateTime;
use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};
use sqlx::{FromRow, MySql, MySqlConnection, QueryBuilder};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

pub fn router() -> Router<StatoApp> {
    Router::new()
        .route("/storico/recenti", get(recenti))
        .route("/storico/giorno/{id}", get(per_giorno))
        .route("/storico/ultime-volte", get(ultime_volte))
        .route("/storico/ultima-volta/{id}", get(ultima_volta))
        .route("/storico/andamento/{id}", get(andamento))
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SerieVista {
    pub id: i64,
    pub esercizio_giorno_id: i64,
    pub numero_serie: Option<i32>,
    pub lato: Option<String>,
    pub ripetizioni_effettuate: Option<i32>,
    pub carico_effettivo: Option<f64>,
    pub esercizio_id: i64,
}

#[derive(Serialize)]
struct Trend {
    tipo: &'static str,
    titolo: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EsercizioStorico {
    esercizio_giorno_id: i64,
    nome: String,
    serie: Vec<SerieVista>,
    serie_minime: Vec<SerieVista>,
    trend: Option<Trend>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StoricoVoce {
    id: i64,
    giorno_id: i64,
    giorno_nome: String,
    #[serde(serialize_with = "data_ora::serialize")]
    data_inizio: Option<NaiveDateTime>,
    #[serde(serialize_with = "data_ora::serialize")]
    data_fine: Option<NaiveDateTime>,
    stato: Option<String>,
    esercizi: Vec<EsercizioStorico>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PuntoAndamento {
    #[serde(serialize_with = "data_ora::serialize")]
    data: Option<NaiveDateTime>,
    carico_massimo: f64,
    ripetizioni: i32,
    massimale: Option<f64>,
}

#[derive(Serialize)]
struct Andamento {
    nome: String,
    punti: Vec<PuntoAndamento>,
    record: Option<Primato>,
}

struct UltimaVolta(Vec<(i64, Vec<SerieVista>)>);

impl Serialize for UltimaVolta {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut mappa = s.serialize_map(Some(self.0.len()))?;
        for (chiave, serie) in &self.0 {
            mappa.serialize_entry(&chiave.to_string(), serie)?;
        }
        mappa.end()
    }
}

#[derive(FromRow, Clone, Debug)]
pub struct RigaSerie {
    pub id: i64,
    pub allenamento_id: i64,
    pub esercizio_giorno_id: i64,
    pub numero_serie: Option<i32>,
    pub lato: Option<String>,
    pub ripetizioni_effettuate: Option<i32>,
    pub carico_effettivo: Option<f64>,
    pub esercizio_id: i64,
    pub nome_catalogo: Option<String>,
    pub nome_esercizio: Option<String>,
    pub nome_slot: String,
}

impl RigaSerie {
    fn senza_lato(&self) -> bool {
        self.lato.as_deref().is_none_or(|l| l.trim().is_empty())
    }

    fn ripetizioni(&self) -> i32 {
        self.ripetizioni_effettuate.unwrap_or(0)
    }

    fn chiave(&self) -> (i64, Option<i32>) {
        (self.esercizio_giorno_id, self.numero_serie)
    }

    fn nome(&self) -> String {
        if let Some(nome) = &self.nome_catalogo {
            return nome.clone();
        }
        match &self.nome_esercizio {
            Some(n) if !n.trim().is_empty() => n.clone(),
            _ => self.nome_slot.clone(),
        }
    }

    fn vista(&self, togli_lato: bool) -> SerieVista {
        SerieVista {
            id: self.id,
            esercizio_giorno_id: self.esercizio_giorno_id,
            numero_serie: self.numero_serie,
            lato: if togli_lato || self.senza_lato() { None } else { self.lato.clone() },
            ripetizioni_effettuate: self.ripetizioni_effettuate,
            carico_effettivo: self.carico_effettivo,
            esercizio_id: self.esercizio_id,
        }
    }
}

const SELEZIONE_SERIE: &str = "SELECT s.id, s.allenamento_id, s.esercizio_giorno_id, s.numero_serie, s.lato, \
     s.ripetizioni_effettuate, s.carico_effettivo, COALESCE(s.esercizio_id, eg.esercizio_id) AS esercizio_id, \
     e.nome AS nome_catalogo, s.nome_esercizio, es.nome AS nome_slot \
     FROM serie_eseguita s JOIN esercizio_giorno eg ON eg.id = s.esercizio_giorno_id \
     JOIN esercizio es ON es.id = eg.esercizio_id LEFT JOIN esercizio e ON e.id = s.esercizio_id";

pub async fn serie_di(conn: &mut MySqlConnection, allenamento_id: i64) -> Result<Vec<RigaSerie>, sqlx::Error> {
    sqlx::query_as::<_, RigaSerie>(&format!("{SELEZIONE_SERIE} WHERE s.allenamento_id = ? ORDER BY s.id"))
        .bind(allenamento_id)
        .fetch_all(conn)
        .await
}

async fn serie_degli_allenamenti(
    conn: &mut MySqlConnection,
    ids: impl IntoIterator<Item = i64>,
) -> Result<HashMap<i64, Vec<RigaSerie>>, sqlx::Error> {
    let ids: Vec<i64> = ids.into_iter().collect::<HashSet<_>>().into_iter().collect();
    let mut gruppi: HashMap<i64, Vec<RigaSerie>> = HashMap::new();
    if ids.is_empty() {
        return Ok(gruppi);
    }
    let mut qb = QueryBuilder::<MySql>::new(format!("{SELEZIONE_SERIE} WHERE s.allenamento_id IN ("));
    let mut separati = qb.separated(", ");
    for id in ids {
        separati.push_bind(id);
    }
    separati.push_unseparated(") ORDER BY s.id");
    for riga in qb.build_query_as::<RigaSerie>().fetch_all(conn).await? {
        gruppi.entry(riga.allenamento_id).or_default().push(riga);
    }
    Ok(gruppi)
}

async fn storico_del_giorno(
    conn: &mut MySqlConnection,
    utente_id: i64,
    giorno_id: i64,
) -> Result<Vec<RigaAllenamento>, sqlx::Error> {
    sqlx::query_as::<_, RigaAllenamento>(&format!(
        "{SELEZIONE_ALLENAMENTO} WHERE a.utente_id = ? AND a.giorno_id = ? ORDER BY a.data_inizio DESC"
    ))
    .bind(utente_id)
    .bind(giorno_id)
    .fetch_all(conn)
    .await
}

fn ordine(a: &SerieVista, b: &SerieVista) -> Ordering {
    let numero = match (a.numero_serie, b.numero_serie) {
        (Some(x), Some(y)) => x.cmp(&y),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    };
    let destro = |s: &SerieVista| s.lato.as_deref() == Some("DX");
    numero.then(destro(a).cmp(&destro(b)))
}

pub fn compatta(serie: &[RigaSerie]) -> Vec<SerieVista> {
    let mut deboli: HashMap<(i64, Option<i32>), &RigaSerie> = HashMap::new();
    for s in serie.iter().filter(|s| !s.senza_lato()) {
        deboli
            .entry(s.chiave())
            .and_modify(|d| {
                if s.ripetizioni() < d.ripetizioni() {
                    *d = s;
                }
            })
            .or_insert(s);
    }
    let mut fatti = HashSet::new();
    let mut esito = Vec::new();
    for s in serie {
        if s.senza_lato() {
            esito.push(s.vista(false));
        } else if fatti.insert(s.chiave()) {
            esito.push(deboli[&s.chiave()].vista(true));
        }
    }
    esito
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Riepilogo {
    totale_ripetizioni: i32,
    carico_massimo: f64,
}

fn riepilogo<'a>(serie: impl IntoIterator<Item = &'a SerieVista>) -> HashMap<i64, Riepilogo> {
    let mut esito: HashMap<i64, Riepilogo> = HashMap::new();
    for s in serie {
        let nuovo = Riepilogo {
            totale_ripetizioni: s.ripetizioni_effettuate.unwrap_or(0),
            carico_massimo: s.carico_effettivo.unwrap_or(0.0),
        };
        esito
            .entry(s.esercizio_giorno_id)
            .and_modify(|r| {
                r.totale_ripetizioni = r.totale_ripetizioni.wrapping_add(nuovo.totale_ripetizioni);
                r.carico_massimo = r.carico_massimo.max(nuovo.carico_massimo);
            })
            .or_insert(nuovo);
    }
    esito
}

fn trend(attuale: Option<&Riepilogo>, precedente: Option<&Riepilogo>) -> Option<Trend> {
    let (att, prec) = (attuale?, precedente?);
    let (tipo, titolo) = if att.carico_massimo > prec.carico_massimo {
        ("su", "Carico aumentato")
    } else if att.carico_massimo < prec.carico_massimo {
        ("giu", "Carico diminuito")
    } else if att.totale_ripetizioni > prec.totale_ripetizioni {
        ("su", "Ripetizioni aumentate")
    } else if att.totale_ripetizioni < prec.totale_ripetizioni {
        ("giu", "Ripetizioni diminuite")
    } else {
        ("uguale", "Invariato rispetto alla sessione precedente")
    };
    Some(Trend { tipo, titolo })
}

fn ordinate(serie: &[SerieVista], esercizio_giorno_id: i64) -> Vec<SerieVista> {
    let mut scelte: Vec<SerieVista> =
        serie.iter().filter(|s| s.esercizio_giorno_id == esercizio_giorno_id).cloned().collect();
    scelte.sort_by(ordine);
    scelte
}

fn precedente<'a>(storico: &'a [RigaAllenamento], id: i64) -> Option<&'a RigaAllenamento> {
    storico.windows(2).find(|coppia| coppia[0].id == id).map(|coppia| &coppia[1])
}

fn voce(a: &RigaAllenamento, prec: Option<&RigaAllenamento>, serie: &HashMap<i64, Vec<RigaSerie>>) -> StoricoVoce {
    let vuota = Vec::new();
    let mie = serie.get(&a.id).unwrap_or(&vuota);
    let tutte: Vec<SerieVista> = mie.iter().map(|s| s.vista(false)).collect();
    let minime = compatta(mie);
    let attuale = riepilogo(&minime);

    let mut esercizio_di: HashMap<i64, i64> = HashMap::new();
    for s in &minime {
        esercizio_di.entry(s.esercizio_giorno_id).or_insert(s.esercizio_id);
    }
    let precedente = match prec {
        None => HashMap::new(),
        Some(p) => {
            let compattate = compatta(serie.get(&p.id).unwrap_or(&vuota));
            riepilogo(compattate.iter().filter(|s| esercizio_di.get(&s.esercizio_giorno_id) == Some(&s.esercizio_id)))
        }
    };

    let mut visti = HashSet::new();
    let esercizi = mie
        .iter()
        .filter(|s| visti.insert(s.esercizio_giorno_id))
        .map(|s| {
            let eg = s.esercizio_giorno_id;
            EsercizioStorico {
                esercizio_giorno_id: eg,
                nome: s.nome(),
                serie: ordinate(&tutte, eg),
                serie_minime: ordinate(&minime, eg),
                trend: trend(attuale.get(&eg), precedente.get(&eg)),
            }
        })
        .collect();

    StoricoVoce {
        id: a.id,
        giorno_id: a.giorno_id,
        giorno_nome: a.giorno_nome.clone(),
        data_inizio: a.data_inizio,
        data_fine: a.data_fine,
        stato: a.stato.clone(),
        esercizi,
    }
}

fn leggi_limite(valore: Option<&str>) -> Risultato<i64> {
    match valore.map(str::trim).filter(|v| !v.is_empty()) {
        None => Ok(8),
        Some(v) => v
            .parse::<i32>()
            .map(|n| n.clamp(1, 100) as i64)
            .map_err(|_| ErroreApi::richiesta_non_valida("Valore non valido.")),
    }
}

async fn recenti(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Query(parametri): Query<HashMap<String, String>>,
) -> Risultato<Json<Vec<StoricoVoce>>> {
    let limite = leggi_limite(parametri.get("limite").map(String::as_str))?;
    let mut conn = stato.db.acquire().await?;
    let lista = sqlx::query_as::<_, RigaAllenamento>(&format!(
        "{SELEZIONE_ALLENAMENTO} WHERE a.utente_id = ? ORDER BY a.data_inizio DESC LIMIT ?"
    ))
    .bind(utente.id)
    .bind(limite)
    .fetch_all(&mut *conn)
    .await?;

    let mut storici: HashMap<i64, Vec<RigaAllenamento>> = HashMap::new();
    for a in &lista {
        if !storici.contains_key(&a.giorno_id) {
            let storico = storico_del_giorno(&mut conn, utente.id, a.giorno_id).await?;
            storici.insert(a.giorno_id, storico);
        }
    }
    let precedenti: Vec<Option<&RigaAllenamento>> =
        lista.iter().map(|a| precedente(&storici[&a.giorno_id], a.id)).collect();
    let ids = lista.iter().map(|a| a.id).chain(precedenti.iter().flatten().map(|p| p.id));
    let serie = serie_degli_allenamenti(&mut conn, ids).await?;
    Ok(Json(lista.iter().zip(&precedenti).map(|(a, p)| voce(a, *p, &serie)).collect()))
}

async fn per_giorno(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Path(giorno_id): Path<i64>,
) -> Risultato<Json<Vec<StoricoVoce>>> {
    let mut conn = stato.db.acquire().await?;
    let storico = storico_del_giorno(&mut conn, utente.id, giorno_id).await?;
    let serie = serie_degli_allenamenti(&mut conn, storico.iter().map(|a| a.id)).await?;
    Ok(Json(storico.iter().map(|a| voce(a, precedente(&storico, a.id), &serie)).collect()))
}

pub async fn esercizi_attuali(conn: &mut MySqlConnection, giorno_id: i64) -> Result<HashMap<i64, i64>, sqlx::Error> {
    Ok(sqlx::query_as::<_, (i64, i64)>("SELECT id, esercizio_id FROM esercizio_giorno WHERE giorno_id = ?")
        .bind(giorno_id)
        .fetch_all(conn)
        .await?
        .into_iter()
        .collect())
}

async fn ultima_del_giorno(
    conn: &mut MySqlConnection,
    utente_id: i64,
    giorno_id: i64,
    escluso: i64,
) -> Result<UltimaVolta, sqlx::Error> {
    let mut esito: Vec<(i64, Vec<SerieVista>)> = Vec::new();
    let precedente = sqlx::query_scalar::<_, i64>(
        "SELECT id FROM allenamento WHERE utente_id = ? AND giorno_id = ? AND id <> ? AND stato = 'COMPLETATO' \
         ORDER BY data_inizio DESC LIMIT 1",
    )
    .bind(utente_id)
    .bind(giorno_id)
    .bind(escluso)
    .fetch_optional(&mut *conn)
    .await?;
    let Some(precedente) = precedente else {
        return Ok(UltimaVolta(esito));
    };
    let attuali = esercizi_attuali(conn, giorno_id).await?;
    for s in compatta(&serie_di(conn, precedente).await?) {
        if attuali.get(&s.esercizio_giorno_id) != Some(&s.esercizio_id) {
            continue;
        }
        match esito.iter_mut().find(|(eg, _)| *eg == s.esercizio_giorno_id) {
            Some((_, lista)) => lista.push(s),
            None => esito.push((s.esercizio_giorno_id, vec![s])),
        }
    }
    for (_, lista) in &mut esito {
        lista.sort_by(ordine);
    }
    Ok(UltimaVolta(esito))
}

async fn ultima_volta(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Path(allenamento_id): Path<i64>,
) -> Risultato<Json<UltimaVolta>> {
    let mut conn = stato.db.acquire().await?;
    let corrente = allenamenti::trova(&mut conn, allenamento_id, utente.id, false).await?;
    Ok(Json(ultima_del_giorno(&mut conn, utente.id, corrente.giorno_id, allenamento_id).await?))
}

async fn ultime_volte(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
) -> Risultato<Json<HashMap<i64, UltimaVolta>>> {
    let mut conn = stato.db.acquire().await?;
    let giorni = sqlx::query_scalar::<_, i64>(
        "SELECT g.id FROM giorno g JOIN scheda s ON s.id = g.scheda_id WHERE s.utente_id = ?",
    )
    .bind(utente.id)
    .fetch_all(&mut *conn)
    .await?;
    let mut esito = HashMap::new();
    for giorno in giorni {
        esito.insert(giorno, ultima_del_giorno(&mut conn, utente.id, giorno, 0).await?);
    }
    Ok(Json(esito))
}

async fn andamento(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Path(eg_id): Path<i64>,
) -> Risultato<Json<Andamento>> {
    let mut conn = stato.db.acquire().await?;
    let (giorno_id, esercizio_id, nome) = sqlx::query_as::<_, (i64, i64, String)>(
        "SELECT eg.giorno_id, eg.esercizio_id, e.nome FROM esercizio_giorno eg \
         JOIN esercizio e ON e.id = eg.esercizio_id JOIN giorno g ON g.id = eg.giorno_id \
         JOIN scheda sc ON sc.id = g.scheda_id WHERE eg.id = ? AND sc.utente_id = ?",
    )
    .bind(eg_id)
    .bind(utente.id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or_else(|| ErroreApi::richiesta_non_valida(format!("Esercizio del giorno non trovato: {eg_id}")))?;

    let storico = storico_del_giorno(&mut conn, utente.id, giorno_id).await?;
    let serie = serie_degli_allenamenti(&mut conn, storico.iter().map(|a| a.id)).await?;
    let punti = storico
        .iter()
        .rev()
        .filter_map(|a| {
            let mie: Vec<RigaSerie> = serie
                .get(&a.id)
                .into_iter()
                .flatten()
                .filter(|s| s.esercizio_giorno_id == eg_id && s.esercizio_id == esercizio_id)
                .cloned()
                .collect();
            let compattate = compatta(&mie);
            riepilogo(&compattate).get(&eg_id).map(|r| PuntoAndamento {
                data: a.data_inizio,
                carico_massimo: r.carico_massimo,
                ripetizioni: r.totale_ripetizioni,
                massimale: record::massimale(compattate.iter().map(|s| (s.carico_effettivo, s.ripetizioni_effettuate))),
            })
        })
        .collect();
    let record = record::dell_esercizio(&mut conn, utente.id, esercizio_id).await?;
    Ok(Json(Andamento { nome, punti, record }))
}

#[cfg(test)]
pub mod test {
    use super::*;

    pub fn riga(id: i64, eg: i64, numero: i32, lato: Option<&str>, rip: Option<i32>, carico: Option<f64>) -> RigaSerie {
        RigaSerie {
            id,
            allenamento_id: 1,
            esercizio_giorno_id: eg,
            numero_serie: Some(numero),
            lato: lato.map(str::to_owned),
            ripetizioni_effettuate: rip,
            carico_effettivo: carico,
            esercizio_id: 100 + eg,
            nome_catalogo: None,
            nome_esercizio: None,
            nome_slot: "Slot".into(),
        }
    }

    #[test]
    fn compatta_tiene_il_lato_piu_debole() {
        let serie = vec![
            riga(1, 7, 1, Some("SX"), Some(10), Some(20.0)),
            riga(2, 7, 1, Some("DX"), Some(8), Some(20.0)),
            riga(3, 8, 1, None, Some(5), None),
            riga(4, 7, 2, Some("DX"), Some(9), Some(22.0)),
            riga(5, 7, 2, Some("SX"), Some(9), Some(21.0)),
            riga(6, 8, 2, Some(" "), Some(6), None),
        ];
        let esito = compatta(&serie);
        let ids: Vec<i64> = esito.iter().map(|s| s.id).collect();
        assert_eq!(ids, vec![2, 3, 4, 6]);
        assert!(esito.iter().all(|s| s.lato.is_none()));
    }

    #[test]
    fn ordine_numero_poi_destro() {
        let mut serie: Vec<SerieVista> = vec![
            riga(1, 7, 2, Some("DX"), None, None).vista(false),
            riga(2, 7, 1, Some("DX"), None, None).vista(false),
            riga(3, 7, 2, Some("SX"), None, None).vista(false),
            riga(4, 7, 1, Some("SX"), None, None).vista(false),
        ];
        serie.push(SerieVista { numero_serie: None, ..serie[0].clone() });
        serie.sort_by(ordine);
        let ids: Vec<(i64, Option<String>)> = serie.iter().map(|s| (s.id, s.lato.clone())).collect();
        assert_eq!(ids[0].0, 4);
        assert_eq!(ids[1].0, 2);
        assert_eq!(ids[2].0, 3);
        assert_eq!(ids[3].0, 1);
        assert_eq!(serie[4].numero_serie, None);
    }

    #[test]
    fn trend_carico_prima_delle_ripetizioni() {
        let r = |rip, car| Riepilogo { totale_ripetizioni: rip, carico_massimo: car };
        assert_eq!(trend(Some(&r(10, 50.0)), Some(&r(30, 40.0))).unwrap().titolo, "Carico aumentato");
        assert_eq!(trend(Some(&r(30, 40.0)), Some(&r(10, 50.0))).unwrap().tipo, "giu");
        assert_eq!(trend(Some(&r(31, 40.0)), Some(&r(30, 40.0))).unwrap().titolo, "Ripetizioni aumentate");
        assert_eq!(trend(Some(&r(30, 40.0)), Some(&r(30, 40.0))).unwrap().tipo, "uguale");
        assert!(trend(Some(&r(30, 40.0)), None).is_none());
    }

    #[test]
    fn limite_limitato() {
        assert_eq!(leggi_limite(None).unwrap(), 8);
        assert_eq!(leggi_limite(Some("0")).unwrap(), 1);
        assert_eq!(leggi_limite(Some("-4")).unwrap(), 1);
        assert_eq!(leggi_limite(Some("500")).unwrap(), 100);
        assert!(leggi_limite(Some("x")).is_err());
    }
}
