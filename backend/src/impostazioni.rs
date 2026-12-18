use crate::errore::{ErroreApi, Risultato};
use crate::estrattori::Json;
use crate::modello::numero_semplice;
use crate::sicurezza::UtenteAutenticato;
use crate::stato::StatoApp;
use axum::extract::State;
use axum::routing::get;
use axum::Router;
use regex::Regex;
use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};
use sqlx::MySqlConnection;
use std::fmt;
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tipo {
    Numero,
    Booleano,
    Accento,
    Avvicinamento,
}

const ACCENTI: [&str; 6] = ["blu", "verde", "arancione", "viola", "rosso", "bianco"];

static COLORE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^#[0-9a-f]{6}$").unwrap());

static AVVICINAMENTO: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^$|^[0-9]{1,3}:[0-9]{1,2}(,[0-9]{1,3}:[0-9]{1,2}){0,9}$").unwrap());

fn tipo(chiave: &str) -> Option<Tipo> {
    Some(match chiave {
        "passoKg" | "incrementoKg" | "durataObiettivo" | "recuperoDurata" | "recuperoUnilaterale" => Tipo::Numero,
        "avvicinamentoAttivo" | "storicoSoloMinimo" | "usaRange" | "applicaSuggerimenti" | "recuperoAuto"
        | "allarmeApp" | "vetro" | "temaChiaro" => Tipo::Booleano,
        "accento" => Tipo::Accento,
        "avvicinamentoSerie" => Tipo::Avvicinamento,
        _ => return None,
    })
}

pub fn router() -> Router<StatoApp> {
    Router::new().route("/impostazioni", get(leggi).put(salva))
}

pub struct CorpoOrdinato(Vec<(String, Value)>);

impl<'de> Deserialize<'de> for CorpoOrdinato {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Visita;
        impl<'de> Visitor<'de> for Visita {
            type Value = CorpoOrdinato;

            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("un oggetto JSON")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut mappa: A) -> Result<Self::Value, A::Error> {
                let mut voci: Vec<(String, Value)> = Vec::new();
                while let Some((chiave, valore)) = mappa.next_entry::<String, Value>()? {
                    match voci.iter_mut().find(|(k, _)| *k == chiave) {
                        Some(voce) => voce.1 = valore,
                        None => voci.push((chiave, valore)),
                    }
                }
                Ok(CorpoOrdinato(voci))
            }
        }
        d.deserialize_map(Visita)
    }
}

fn in_testo(tipo: Tipo, valore: &Value) -> Option<String> {
    match (tipo, valore) {
        (Tipo::Numero, Value::Number(n)) => {
            n.as_f64().filter(|v| v.is_finite() && (0.0..=10000.0).contains(v)).map(numero_semplice)
        }
        (Tipo::Booleano, Value::Bool(b)) => Some(b.to_string()),
        (Tipo::Accento, Value::String(s)) if ACCENTI.contains(&s.as_str()) || COLORE.is_match(s) => Some(s.clone()),
        (Tipo::Avvicinamento, Value::String(s)) if AVVICINAMENTO.is_match(s) => Some(s.clone()),
        _ => None,
    }
}

fn in_valore(tipo: Tipo, testo: Option<String>) -> Option<Value> {
    match tipo {
        Tipo::Numero => {
            let numero = testo?.trim().parse::<f64>().ok().filter(|v| v.is_finite())?;
            serde_json::Number::from_f64(numero).map(Value::Number)
        }
        Tipo::Booleano => Some(Value::Bool(testo.is_some_and(|t| t.eq_ignore_ascii_case("true")))),
        Tipo::Accento | Tipo::Avvicinamento => Some(testo.map_or(Value::Null, Value::String)),
    }
}

async fn impostazioni(conn: &mut MySqlConnection, utente_id: i64) -> Result<Map<String, Value>, sqlx::Error> {
    let righe = sqlx::query_as::<_, (String, Option<String>)>(
        "SELECT chiave, valore FROM utente_impostazioni WHERE utente_id = ?",
    )
    .bind(utente_id)
    .fetch_all(conn)
    .await?;
    Ok(righe
        .into_iter()
        .filter_map(|(chiave, testo)| {
            let valore = in_valore(tipo(&chiave)?, testo)?;
            Some((chiave, valore))
        })
        .collect())
}

async fn leggi(State(stato): State<StatoApp>, utente: UtenteAutenticato) -> Risultato<Json<Map<String, Value>>> {
    let mut conn = stato.db.acquire().await?;
    Ok(Json(impostazioni(&mut conn, utente.id).await?))
}

fn valida(corpo: CorpoOrdinato) -> Risultato<Vec<(String, String)>> {
    let mut nuove = Vec::new();
    for (chiave, valore) in corpo.0 {
        let Some(t) = tipo(&chiave) else { continue };
        let testo = in_testo(t, &valore)
            .ok_or_else(|| ErroreApi::richiesta_non_valida(format!("Impostazione non valida: {chiave}")))?;
        nuove.push((chiave, testo));
    }
    Ok(nuove)
}

async fn salva(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Json(corpo): Json<CorpoOrdinato>,
) -> Risultato<Json<Map<String, Value>>> {
    let nuove = valida(corpo)?;
    let mut tx = stato.db.begin().await?;
    for (chiave, testo) in nuove {
        sqlx::query(
            "INSERT INTO utente_impostazioni (utente_id, chiave, valore) VALUES (?, ?, ?) AS nuova \
             ON DUPLICATE KEY UPDATE valore = nuova.valore",
        )
        .bind(utente.id)
        .bind(chiave)
        .bind(testo)
        .execute(&mut *tx)
        .await?;
    }
    let esito = impostazioni(&mut tx, utente.id).await?;
    tx.commit().await?;
    Ok(Json(esito))
}

#[cfg(test)]
mod test {
    use super::*;
    use serde_json::json;

    fn corpo(testo: &str) -> CorpoOrdinato {
        serde_json::from_str(testo).unwrap()
    }

    #[test]
    fn numeri_come_bigdecimal() {
        assert_eq!(in_testo(Tipo::Numero, &json!(2)).as_deref(), Some("2"));
        assert_eq!(in_testo(Tipo::Numero, &json!(2.50)).as_deref(), Some("2.5"));
        assert_eq!(in_testo(Tipo::Numero, &json!(10000)).as_deref(), Some("10000"));
        assert_eq!(in_testo(Tipo::Numero, &json!(-0.0)).as_deref(), Some("0"));
        assert_eq!(in_testo(Tipo::Numero, &json!(10000.5)), None);
        assert_eq!(in_testo(Tipo::Numero, &json!(-1)), None);
        assert_eq!(in_testo(Tipo::Numero, &json!("2")), None);
    }

    #[test]
    fn altri_tipi() {
        assert_eq!(in_testo(Tipo::Booleano, &json!(true)).as_deref(), Some("true"));
        assert_eq!(in_testo(Tipo::Booleano, &json!("true")), None);
        assert_eq!(in_testo(Tipo::Accento, &json!("viola")).as_deref(), Some("viola"));
        assert_eq!(in_testo(Tipo::Accento, &json!("Viola")), None);
        assert_eq!(in_testo(Tipo::Accento, &json!("#3d7bff")).as_deref(), Some("#3d7bff"));
        for errato in ["#3D7BFF", "#3d7bf", "#3d7bff0", "3d7bff", "#3d7bff\n", "red;}", ""] {
            assert_eq!(in_testo(Tipo::Accento, &json!(errato)), None, "{errato}");
        }
        assert_eq!(tipo("temaChiaro"), Some(Tipo::Booleano));
        assert_eq!(in_testo(Tipo::Avvicinamento, &json!("")).as_deref(), Some(""));
        assert_eq!(in_testo(Tipo::Avvicinamento, &json!("50:8,70:5")).as_deref(), Some("50:8,70:5"));
        assert_eq!(in_testo(Tipo::Avvicinamento, &json!("50:8,")), None);
        assert_eq!(in_testo(Tipo::Avvicinamento, &json!("٥٠:8")), None);
    }

    #[test]
    fn primo_errore_nell_ordine_del_corpo() {
        let errore = valida(corpo(r#"{"vetro": 1, "accento": "nero"}"#)).unwrap_err();
        assert_eq!(errore.messaggio, "Impostazione non valida: vetro");
        let valide = valida(corpo(r#"{"ignota": null, "vetro": false, "passoKg": 1.25}"#)).unwrap();
        assert_eq!(valide, vec![("vetro".into(), "false".into()), ("passoKg".into(), "1.25".into())]);
    }

    #[test]
    fn lettura_tollerante() {
        assert_eq!(in_valore(Tipo::Numero, Some("2".into())), Some(json!(2.0)));
        assert_eq!(in_valore(Tipo::Numero, Some("x".into())), None);
        assert_eq!(in_valore(Tipo::Booleano, Some("TRUE".into())), Some(json!(true)));
        assert_eq!(in_valore(Tipo::Booleano, Some("si".into())), Some(json!(false)));
    }
}
