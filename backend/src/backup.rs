use crate::account::svuota_dati;
use crate::allenamenti::{completa, RigaAllenamento, SELEZIONE_ALLENAMENTO};
use crate::errore::{ErroreApi, Risultato};
use crate::esercizi::CorpoEsercizio;
use crate::esercizi_giorno::CorpoEsercizioGiorno;
use crate::estrattori::Json;
use crate::modello::{
    adesso, data_ora, esercizi_giorno_delle_serie, giorni_degli_allenamenti, schede_complete, Esercizio,
    EsercizioGiorno, Giorno, RigaScheda, Scheda,
};
use crate::peso::{PesoCorporeo, KG_MAX, KG_MIN};
use crate::schede::{CorpoGiorno, CorpoScheda};
use crate::sicurezza::UtenteAutenticato;
use crate::stato::StatoApp;
use axum::extract::State;
use axum::http::header;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::Router;
use chrono::{Local, NaiveDate, NaiveDateTime, NaiveTime, SubsecRound, TimeDelta};
use serde::Serialize;
use serde_json::{Map, Value};
use sqlx::{FromRow, MySqlConnection};
use std::collections::{BTreeMap, HashMap};

pub fn router() -> Router<StatoApp> {
    Router::new().route("/export", get(esporta)).route("/import", post(importa))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SerieEsportata {
    id: i64,
    esercizio_giorno: Option<EsercizioGiorno>,
    esercizio: Option<Esercizio>,
    nome_esercizio: Option<String>,
    numero_serie: Option<i32>,
    lato: Option<String>,
    ripetizioni_effettuate: Option<i32>,
    carico_effettivo: Option<f64>,
    #[serde(serialize_with = "data_ora::serialize")]
    timestamp_completamento: Option<NaiveDateTime>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AllenamentoEsportato {
    id: i64,
    giorno: Option<Giorno>,
    #[serde(serialize_with = "data_ora::serialize")]
    data_inizio: Option<NaiveDateTime>,
    #[serde(serialize_with = "data_ora::serialize")]
    data_fine: Option<NaiveDateTime>,
    stato: Option<String>,
    serie_eseguite: Vec<SerieEsportata>,
    serie_extra: BTreeMap<i64, Option<i32>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Esportazione {
    versione: i32,
    esportato_il: String,
    esercizi: Vec<Esercizio>,
    schede: Vec<Scheda>,
    allenamenti: Vec<AllenamentoEsportato>,
    peso: Vec<PesoCorporeo>,
}

#[derive(FromRow)]
struct RigaSerie {
    id: i64,
    allenamento_id: i64,
    esercizio_giorno_id: i64,
    esercizio_id: Option<i64>,
    esercizio_nome: Option<String>,
    esercizio_gruppo: Option<String>,
    nome_esercizio: Option<String>,
    numero_serie: Option<i32>,
    lato: Option<String>,
    ripetizioni_effettuate: Option<i32>,
    carico_effettivo: Option<f64>,
    timestamp_completamento: Option<NaiveDateTime>,
}

async fn esporta(State(stato): State<StatoApp>, utente: UtenteAutenticato) -> Risultato<impl IntoResponse> {
    let mut tx = stato.db.begin().await?;
    let esercizi = sqlx::query_as::<_, Esercizio>(
        "SELECT id, nome, gruppo_muscolare FROM esercizio WHERE utente_id = ? ORDER BY nome",
    )
    .bind(utente.id)
    .fetch_all(&mut *tx)
    .await?;
    let righe_schede = sqlx::query_as::<_, RigaScheda>(
        "SELECT id, nome, descrizione, data_creazione FROM scheda WHERE utente_id = ? ORDER BY id",
    )
    .bind(utente.id)
    .fetch_all(&mut *tx)
    .await?;
    let schede = schede_complete(&mut tx, righe_schede).await?;
    let righe_allenamenti = sqlx::query_as::<_, RigaAllenamento>(&format!(
        "{SELEZIONE_ALLENAMENTO} WHERE a.utente_id = ? ORDER BY a.data_inizio DESC"
    ))
    .bind(utente.id)
    .fetch_all(&mut *tx)
    .await?;
    let allenamenti = completa(&mut tx, righe_allenamenti).await?;
    let giorni = giorni_degli_allenamenti(&mut tx, utente.id).await?;
    let esercizi_giorno = esercizi_giorno_delle_serie(&mut tx, utente.id).await?;
    let righe_serie = sqlx::query_as::<_, RigaSerie>(
        "SELECT s.id, s.allenamento_id, s.esercizio_giorno_id, s.esercizio_id, e.nome AS esercizio_nome, \
         e.gruppo_muscolare AS esercizio_gruppo, s.nome_esercizio, s.numero_serie, s.lato, \
         s.ripetizioni_effettuate, s.carico_effettivo, s.timestamp_completamento \
         FROM serie_eseguita s JOIN allenamento a ON a.id = s.allenamento_id \
         LEFT JOIN esercizio e ON e.id = s.esercizio_id WHERE a.utente_id = ? ORDER BY s.id",
    )
    .bind(utente.id)
    .fetch_all(&mut *tx)
    .await?;
    let peso = sqlx::query_as::<_, PesoCorporeo>(
        "SELECT id, data, kg FROM peso_corporeo WHERE utente_id = ? ORDER BY data",
    )
    .bind(utente.id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let mut serie: HashMap<i64, Vec<SerieEsportata>> = HashMap::new();
    for r in righe_serie {
        let esercizio = match (r.esercizio_id, r.esercizio_nome) {
            (Some(id), Some(nome)) => Some(Esercizio { id, nome, gruppo_muscolare: r.esercizio_gruppo }),
            _ => None,
        };
        serie.entry(r.allenamento_id).or_default().push(SerieEsportata {
            id: r.id,
            esercizio_giorno: esercizi_giorno.get(&r.esercizio_giorno_id).cloned(),
            esercizio,
            nome_esercizio: r.nome_esercizio,
            numero_serie: r.numero_serie,
            lato: r.lato,
            ripetizioni_effettuate: r.ripetizioni_effettuate,
            carico_effettivo: r.carico_effettivo,
            timestamp_completamento: r.timestamp_completamento,
        });
    }
    let allenamenti = allenamenti
        .into_iter()
        .map(|a| AllenamentoEsportato {
            giorno: giorni.get(&a.giorno.id).cloned(),
            serie_eseguite: serie.remove(&a.id).unwrap_or_default(),
            id: a.id,
            data_inizio: a.data_inizio,
            data_fine: a.data_fine,
            stato: a.stato,
            serie_extra: a.serie_extra,
        })
        .collect();

    let corpo = Esportazione {
        versione: 1,
        esportato_il: data_ora::come_java(&adesso()),
        esercizi,
        schede,
        allenamenti,
        peso,
    };
    Ok((
        [(header::CONTENT_DISPOSITION, "attachment; filename=\"gymtracker-backup.json\"")],
        Json(corpo),
    ))
}

type Oggetto<'a> = Option<&'a Map<String, Value>>;

fn obj(valore: Option<&Value>) -> Oggetto<'_> {
    valore.and_then(Value::as_object)
}

fn lista(valore: Option<&Value>) -> &[Value] {
    valore.and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

fn campo<'a>(m: Oggetto<'a>, chiave: &str) -> Option<&'a Value> {
    m.and_then(|m| m.get(chiave))
}

fn decimale_java(d: f64) -> String {
    let assoluto = d.abs();
    if assoluto == 0.0 || (1e-3..1e7).contains(&assoluto) {
        let testo = format!("{d}");
        if testo.contains('.') { testo } else { format!("{testo}.0") }
    } else {
        let scientifico = format!("{d:e}");
        let (mantissa, esponente) = scientifico.split_once('e').unwrap_or((&scientifico, "0"));
        let mantissa = if mantissa.contains('.') { mantissa.to_owned() } else { format!("{mantissa}.0") };
        format!("{mantissa}E{esponente}")
    }
}

fn testo_java(valore: &Value) -> String {
    match valore {
        Value::Null => "null".into(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) if n.is_f64() => decimale_java(n.as_f64().unwrap_or_default()),
        Value::Number(n) => n.to_string(),
        Value::Array(a) => format!("[{}]", a.iter().map(testo_java).collect::<Vec<_>>().join(", ")),
        Value::Object(o) => {
            format!("{{{}}}", o.iter().map(|(k, v)| format!("{k}={}", testo_java(v))).collect::<Vec<_>>().join(", "))
        }
    }
}

fn txt(m: Oggetto, chiave: &str) -> Option<String> {
    let valore = campo(m, chiave)?;
    if valore.is_null() {
        return None;
    }
    let testo = testo_java(valore);
    if testo.trim().is_empty() { None } else { Some(testo.trim().to_owned()) }
}

fn intero(m: Oggetto, chiave: &str) -> Option<i32> {
    let n = campo(m, chiave)?.as_number()?;
    Some(match (n.as_i64(), n.as_u64()) {
        (Some(i), _) => i as i32,
        (None, Some(u)) => u as i32,
        _ => n.as_f64()? as i32,
    })
}

fn reale(m: Oggetto, chiave: &str) -> Option<f64> {
    campo(m, chiave)?.as_number()?.as_f64()
}

fn id(m: Oggetto) -> Option<i64> {
    let n = campo(m, "id")?.as_number()?;
    Some(match (n.as_i64(), n.as_u64()) {
        (Some(i), _) => i,
        (None, Some(u)) => u as i64,
        _ => n.as_f64()? as i64,
    })
}

fn cifre(testo: &str, forma: &str) -> bool {
    testo.len() == forma.len()
        && testo.bytes().zip(forma.bytes()).all(|(c, f)| if f == b'9' { c.is_ascii_digit() } else { c == f })
}

fn data_iso(testo: &str) -> Option<NaiveDate> {
    if !cifre(testo, "9999-99-99") {
        return None;
    }
    NaiveDate::parse_from_str(testo, "%Y-%m-%d").ok()
}

fn ora_iso(testo: &str) -> Option<NaiveTime> {
    let (hm, resto) = testo.split_at_checked(5)?;
    if !cifre(hm, "99:99") {
        return None;
    }
    let (ore, minuti) = (hm[..2].parse().ok()?, hm[3..].parse().ok()?);
    if resto.is_empty() {
        return NaiveTime::from_hms_opt(ore, minuti, 0);
    }
    let resto = resto.strip_prefix(':')?;
    let (ss, frazione) = resto.split_at_checked(2)?;
    if !cifre(ss, "99") {
        return None;
    }
    let secondi = ss.parse().ok()?;
    let nano = match frazione {
        "" => 0,
        f => {
            let f = f.strip_prefix('.')?;
            if f.len() > 9 || !f.bytes().all(|c| c.is_ascii_digit()) {
                return None;
            }
            format!("{f:0<9}").parse().ok()?
        }
    };
    NaiveTime::from_hms_nano_opt(ore, minuti, secondi, nano).filter(|_| secondi < 60)
}

fn data_sola(m: Oggetto, chiave: &str) -> Option<NaiveDate> {
    data_iso(&txt(m, chiave)?)
}

fn data_ora_di(m: Oggetto, chiave: &str) -> Option<NaiveDateTime> {
    let testo = txt(m, chiave)?;
    let (data, ora) = testo.split_once('T')?;
    let valore = data_iso(data)?.and_time(ora_iso(ora)?);
    Some((valore + TimeDelta::nanoseconds(500)).trunc_subsecs(6))
}

fn chiave(nome: &str) -> String {
    nome.trim().to_lowercase()
}

#[derive(Clone)]
struct VoceCatalogo {
    id: i64,
    nome: String,
}

struct Importazione<'c> {
    conn: &'c mut MySqlConnection,
    utente_id: i64,
    catalogo: HashMap<String, VoceCatalogo>,
    esercizi_nuovi: i32,
}

impl Importazione<'_> {
    async fn trova_o_crea(&mut self, m: Oggetto<'_>) -> Risultato<()> {
        let Some(nome) = txt(m, "nome") else { return Ok(()) };
        let k = chiave(&nome);
        if self.catalogo.contains_key(&k) {
            return Ok(());
        }
        let corpo = CorpoEsercizio { nome: Some(nome), gruppo_muscolare: txt(m, "gruppoMuscolare") };
        corpo.valida()?;
        let id = sqlx::query("INSERT INTO esercizio (nome, gruppo_muscolare, utente_id) VALUES (?, ?, ?)")
            .bind(&corpo.nome)
            .bind(&corpo.gruppo_muscolare)
            .bind(self.utente_id)
            .execute(&mut *self.conn)
            .await?
            .last_insert_id() as i64;
        self.catalogo.insert(k, VoceCatalogo { id, nome: corpo.nome.unwrap_or_default() });
        self.esercizi_nuovi += 1;
        Ok(())
    }
}

struct GiornoDaCreare {
    vecchio_id: Option<i64>,
    corpo: CorpoGiorno,
    esercizi: Vec<(Option<i64>, VoceCatalogo, CorpoEsercizioGiorno)>,
}

#[derive(Clone)]
struct SlotCreato {
    id: i64,
    esercizio: VoceCatalogo,
}

#[derive(Serialize)]
struct EsitoImport {
    esercizi: i32,
    schede: i32,
    allenamenti: i32,
    peso: i32,
}

async fn importa(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Json(radice): Json<Map<String, Value>>,
) -> Risultato<Json<EsitoImport>> {
    let radice = Some(&radice);
    if intero(radice, "versione") != Some(1) {
        return Err(ErroreApi::richiesta_non_valida("File non valido: non è un backup di GymTracker."));
    }
    if ["esercizi", "schede", "allenamenti"].iter().any(|k| !campo(radice, k).is_some_and(Value::is_array)) {
        return Err(ErroreApi::richiesta_non_valida("File non valido: mancano esercizi, schede o allenamenti."));
    }
    let oggi = Local::now().date_naive();
    let mut tx = stato.db.begin().await?;
    svuota_dati(&mut tx, utente.id).await?;
    let mut imp = Importazione { conn: &mut tx, utente_id: utente.id, catalogo: HashMap::new(), esercizi_nuovi: 0 };

    for e in lista(campo(radice, "esercizi")) {
        imp.trova_o_crea(obj(Some(e))).await?;
    }

    let mut giorni: HashMap<i64, i64> = HashMap::new();
    let mut slot: HashMap<i64, SlotCreato> = HashMap::new();
    let mut schede = 0;
    for s in lista(campo(radice, "schede")) {
        let sm = obj(Some(s));
        let Some(nome_scheda) = txt(sm, "nome") else { continue };
        let corpo_scheda = CorpoScheda {
            nome: Some(nome_scheda),
            descrizione: txt(sm, "descrizione"),
            data_creazione: Some(Some(data_sola(sm, "dataCreazione").unwrap_or(oggi))),
        };
        let mut da_creare = Vec::new();
        for g in lista(campo(sm, "giorni")) {
            let gm = obj(Some(g));
            let Some(nome_giorno) = txt(gm, "nome") else { continue };
            let mut giorno = GiornoDaCreare {
                vecchio_id: id(gm),
                corpo: CorpoGiorno { nome: Some(nome_giorno), ordine: intero(gm, "ordine") },
                esercizi: Vec::new(),
            };
            for e in lista(campo(gm, "esercizi")) {
                let em = obj(Some(e));
                let es_map = obj(campo(em, "esercizio"));
                let Some(nome_es) = txt(es_map, "nome") else { continue };
                imp.trova_o_crea(es_map).await?;
                let voce = imp.catalogo[&chiave(&nome_es)].clone();
                let corpo = CorpoEsercizioGiorno {
                    serie: intero(em, "serie"),
                    ripetizioni_target: intero(em, "ripetizioniTarget"),
                    ripetizioni_max: intero(em, "ripetizioniMax"),
                    carico: reale(em, "carico"),
                    note: txt(em, "note"),
                    ordine: intero(em, "ordine"),
                    unilaterale: Some(Some(campo(em, "unilaterale") == Some(&Value::Bool(true)))),
                    avvicinamento: Some(Some(campo(em, "avvicinamento") == Some(&Value::Bool(true)))),
                };
                giorno.esercizi.push((id(em), voce, corpo));
            }
            da_creare.push(giorno);
        }

        corpo_scheda.valida()?;
        let scheda_id = sqlx::query("INSERT INTO scheda (nome, descrizione, data_creazione, utente_id) VALUES (?, ?, ?, ?)")
            .bind(&corpo_scheda.nome)
            .bind(&corpo_scheda.descrizione)
            .bind(corpo_scheda.data_creazione.flatten())
            .bind(utente.id)
            .execute(&mut *imp.conn)
            .await?
            .last_insert_id() as i64;
        for giorno in da_creare {
            giorno.corpo.valida()?;
            let giorno_id = sqlx::query("INSERT INTO giorno (nome, ordine, scheda_id) VALUES (?, ?, ?)")
                .bind(&giorno.corpo.nome)
                .bind(giorno.corpo.ordine)
                .bind(scheda_id)
                .execute(&mut *imp.conn)
                .await?
                .last_insert_id() as i64;
            for (vecchio, voce, corpo) in giorno.esercizi {
                corpo.valida()?;
                let eg_id = sqlx::query(
                    "INSERT INTO esercizio_giorno (giorno_id, esercizio_id, serie, ripetizioni_target, ripetizioni_max, \
                     carico, note, ordine, unilaterale, avvicinamento) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                )
                .bind(giorno_id)
                .bind(voce.id)
                .bind(corpo.serie)
                .bind(corpo.ripetizioni_target)
                .bind(corpo.ripetizioni_max)
                .bind(corpo.carico)
                .bind(&corpo.note)
                .bind(corpo.ordine)
                .bind(corpo.unilaterale.flatten())
                .bind(corpo.avvicinamento.flatten())
                .execute(&mut *imp.conn)
                .await?
                .last_insert_id() as i64;
                if let Some(vecchio) = vecchio {
                    slot.insert(vecchio, SlotCreato { id: eg_id, esercizio: voce });
                }
            }
            if let Some(vecchio) = giorno.vecchio_id {
                giorni.insert(vecchio, giorno_id);
            }
        }
        schede += 1;
    }

    let mut allenamenti = 0;
    for a in lista(campo(radice, "allenamenti")) {
        let am = obj(Some(a));
        let giorno = id(obj(campo(am, "giorno"))).and_then(|g| giorni.get(&g).copied());
        let inizio = data_ora_di(am, "dataInizio");
        let (Some(giorno_id), Some(inizio)) = (giorno, inizio) else { continue };
        let stato_allenamento = if txt(am, "stato").as_deref() == Some("IN_CORSO") { "IN_CORSO" } else { "COMPLETATO" };
        let allenamento_id = sqlx::query(
            "INSERT INTO allenamento (utente_id, giorno_id, data_inizio, data_fine, stato) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(utente.id)
        .bind(giorno_id)
        .bind(inizio)
        .bind(data_ora_di(am, "dataFine"))
        .bind(stato_allenamento)
        .execute(&mut *imp.conn)
        .await?
        .last_insert_id() as i64;

        for s in lista(campo(am, "serieEseguite")) {
            let sm = obj(Some(s));
            let eg = id(obj(campo(sm, "esercizioGiorno"))).and_then(|v| slot.get(&v).cloned());
            let (Some(eg), Some(numero), Some(ripetizioni)) =
                (eg, intero(sm, "numeroSerie"), intero(sm, "ripetizioniEffettuate"))
            else {
                continue;
            };
            let esercizio = txt(obj(campo(sm, "esercizio")), "nome")
                .and_then(|n| imp.catalogo.get(&chiave(&n)).cloned())
                .unwrap_or_else(|| eg.esercizio.clone());
            let nome = txt(sm, "nomeEsercizio").unwrap_or_else(|| eg.esercizio.nome.clone());
            let lato = txt(sm, "lato").and_then(|l| match l.to_uppercase().as_str() {
                "SX" => Some("SX"),
                "DX" => Some("DX"),
                _ => None,
            });
            sqlx::query(
                "INSERT INTO serie_eseguita (allenamento_id, esercizio_giorno_id, esercizio_id, nome_esercizio, \
                 numero_serie, lato, ripetizioni_effettuate, carico_effettivo, timestamp_completamento) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(allenamento_id)
            .bind(eg.id)
            .bind(esercizio.id)
            .bind(nome)
            .bind(numero)
            .bind(lato)
            .bind(ripetizioni)
            .bind(reale(sm, "caricoEffettivo"))
            .bind(data_ora_di(sm, "timestampCompletamento").unwrap_or(inizio))
            .execute(&mut *imp.conn)
            .await?;
        }
        allenamenti += 1;
    }

    let mut peso = 0;
    if let Some(misure) = campo(radice, "peso").and_then(Value::as_array) {
        sqlx::query("DELETE FROM peso_corporeo WHERE utente_id = ?").bind(utente.id).execute(&mut *imp.conn).await?;
        let mut valide: Vec<(NaiveDate, f64)> = Vec::new();
        let minima = NaiveDate::from_ymd_opt(1900, 1, 1).unwrap();
        for p in misure {
            let pm = obj(Some(p));
            let (Some(data), Some(kg)) = (data_sola(pm, "data"), reale(pm, "kg")) else { continue };
            if kg.is_nan() || kg < KG_MIN || kg > KG_MAX || data > oggi || data < minima {
                continue;
            }
            let kg = (kg * 100.0 + 0.5).floor() / 100.0;
            match valide.iter_mut().find(|(d, _)| *d == data) {
                Some(voce) => voce.1 = kg,
                None => valide.push((data, kg)),
            }
        }
        for (data, kg) in valide {
            sqlx::query("INSERT INTO peso_corporeo (data, kg, utente_id) VALUES (?, ?, ?)")
                .bind(data)
                .bind(kg)
                .bind(utente.id)
                .execute(&mut *imp.conn)
                .await?;
            peso += 1;
        }
    }

    let esercizi = imp.esercizi_nuovi;
    tx.commit().await?;
    Ok(Json(EsitoImport { esercizi, schede, allenamenti, peso }))
}

#[cfg(test)]
mod test {
    use super::*;
    use serde_json::json;

    #[test]
    fn numeri_e_testi_come_java() {
        assert_eq!(decimale_java(100.0), "100.0");
        assert_eq!(decimale_java(2.5), "2.5");
        assert_eq!(decimale_java(1e10), "1.0E10");
        assert_eq!(decimale_java(1.5e-5), "1.5E-5");
        assert_eq!(decimale_java(0.0), "0.0");
        let m = json!({"a": 12, "b": 1.0, "c": "  x  ", "d": "   ", "e": true, "f": null, "g": [1, "y"]});
        let m = m.as_object();
        assert_eq!(txt(m, "a").as_deref(), Some("12"));
        assert_eq!(txt(m, "b").as_deref(), Some("1.0"));
        assert_eq!(txt(m, "c").as_deref(), Some("x"));
        assert_eq!(txt(m, "d"), None);
        assert_eq!(txt(m, "e").as_deref(), Some("true"));
        assert_eq!(txt(m, "f"), None);
        assert_eq!(txt(m, "g").as_deref(), Some("[1, y]"));
        assert_eq!(txt(m, "manca"), None);
    }

    #[test]
    fn numeri_come_number_java() {
        let m = json!({"a": 1.9, "b": 4294967297_i64, "c": "1", "d": -2.7, "e": 1e20});
        let m = m.as_object();
        assert_eq!(intero(m, "a"), Some(1));
        assert_eq!(intero(m, "b"), Some(1));
        assert_eq!(intero(m, "c"), None);
        assert_eq!(intero(m, "d"), Some(-2));
        assert_eq!(intero(m, "e"), Some(i32::MAX));
        assert_eq!(reale(m, "b"), Some(4294967297.0));
    }

    #[test]
    fn date_iso() {
        let m = json!({
            "a": "2026-12-16T10:20", "b": "2026-12-16T10:20:30.5", "c": "2026-12-16T10:20:30.123456789",
            "d": "2026-12-16 10:20", "e": "2026-12-16T24:00", "f": "2026-12-16T10:20:61", "g": "2026-12-16T10:20:30.",
            "h": "2026-02-30T10:00", "i": "2026-12-16"
        });
        let m = m.as_object();
        assert_eq!(data_ora_di(m, "a").map(|d| data_ora::come_java(&d)).as_deref(), Some("2026-12-16T10:20"));
        assert_eq!(data_ora_di(m, "b").map(|d| data_ora::formatta(&d)).as_deref(), Some("2026-12-16T10:20:30.5"));
        assert_eq!(data_ora_di(m, "c").map(|d| data_ora::formatta(&d)).as_deref(), Some("2026-12-16T10:20:30.123457"));
        let arrotonda = json!({"a": "2026-12-31T23:59:59.9999996", "b": "2026-12-16T10:00:00.0000004"});
        let arrotonda = arrotonda.as_object();
        assert_eq!(data_ora_di(arrotonda, "a").map(|d| data_ora::formatta(&d)).as_deref(), Some("2027-01-01T00:00:00"));
        assert_eq!(data_ora_di(arrotonda, "b").map(|d| data_ora::formatta(&d)).as_deref(), Some("2026-12-16T10:00:00"));
        for k in ["d", "e", "f", "h", "i"] {
            assert_eq!(data_ora_di(m, k), None, "{k}");
        }
        assert!(data_ora_di(m, "g").is_some());
        assert_eq!(data_sola(m, "i"), NaiveDate::from_ymd_opt(2026, 12, 16));
    }
}
