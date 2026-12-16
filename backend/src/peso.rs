use crate::errore::{ErroreApi, Risultato};
use crate::estrattori::{Json, Path};
use crate::sicurezza::UtenteAutenticato;
use crate::stato::StatoApp;
use crate::validazione::{decimale, testo};
use axum::extract::State;
use axum::routing::{delete, get};
use axum::Router;
use chrono::{Local, NaiveDate};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

pub const KG_MIN: f64 = 20.0;
pub const KG_MAX: f64 = 500.0;

pub fn router() -> Router<StatoApp> {
    Router::new().route("/peso", get(elenco).post(salva)).route("/peso/{id}", delete(elimina))
}

#[derive(Serialize, FromRow)]
pub struct PesoCorporeo {
    pub id: i64,
    pub data: NaiveDate,
    pub kg: f64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Misurazione {
    #[serde(deserialize_with = "testo")]
    data: Option<String>,
    #[serde(deserialize_with = "decimale")]
    kg: Option<f64>,
}

fn leggi_data(testo: Option<&str>, oggi: NaiveDate) -> Risultato<NaiveDate> {
    let testo = testo.map(str::trim).filter(|t| !t.is_empty()).ok_or_else(|| ErroreApi::richiesta_non_valida("Scegli la data."))?;
    let non_valida = || ErroreApi::richiesta_non_valida("Data non valida.");
    let forma = testo.len() == 10
        && testo.bytes().enumerate().all(|(i, c)| if i == 4 || i == 7 { c == b'-' } else { c.is_ascii_digit() });
    if !forma {
        return Err(non_valida());
    }
    let data = NaiveDate::parse_from_str(testo, "%Y-%m-%d").map_err(|_| non_valida())?;
    if data > oggi {
        return Err(ErroreApi::richiesta_non_valida("La data non può essere nel futuro."));
    }
    if data < NaiveDate::from_ymd_opt(1900, 1, 1).unwrap() {
        return Err(non_valida());
    }
    Ok(data)
}

fn leggi_kg(kg: Option<f64>) -> Risultato<f64> {
    match kg {
        Some(kg) if !kg.is_nan() && (KG_MIN..=KG_MAX).contains(&kg) => Ok((kg * 100.0 + 0.5).floor() / 100.0),
        _ => Err(ErroreApi::richiesta_non_valida(format!(
            "Il peso deve essere tra {} e {} kg.",
            KG_MIN as i32, KG_MAX as i32
        ))),
    }
}

async fn elenco(State(stato): State<StatoApp>, utente: UtenteAutenticato) -> Risultato<Json<Vec<PesoCorporeo>>> {
    Ok(Json(
        sqlx::query_as::<_, PesoCorporeo>("SELECT id, data, kg FROM peso_corporeo WHERE utente_id = ? ORDER BY data")
            .bind(utente.id)
            .fetch_all(&stato.db)
            .await?,
    ))
}

async fn salva(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Json(m): Json<Misurazione>,
) -> Risultato<Json<PesoCorporeo>> {
    let data = leggi_data(m.data.as_deref(), Local::now().date_naive())?;
    let kg = leggi_kg(m.kg)?;
    let mut tx = stato.db.begin().await?;
    let esistente = sqlx::query_scalar::<_, i64>(
        "SELECT id FROM peso_corporeo WHERE utente_id = ? AND data = ? FOR UPDATE",
    )
    .bind(utente.id)
    .bind(data)
    .fetch_optional(&mut *tx)
    .await?;
    let id = match esistente {
        Some(id) => {
            sqlx::query("UPDATE peso_corporeo SET kg = ? WHERE id = ?").bind(kg).bind(id).execute(&mut *tx).await?;
            id
        }
        None => sqlx::query("INSERT INTO peso_corporeo (data, kg, utente_id) VALUES (?, ?, ?)")
            .bind(data)
            .bind(kg)
            .bind(utente.id)
            .execute(&mut *tx)
            .await?
            .last_insert_id() as i64,
    };
    tx.commit().await?;
    Ok(Json(PesoCorporeo { id, data, kg }))
}

async fn elimina(State(stato): State<StatoApp>, utente: UtenteAutenticato, Path(id): Path<i64>) -> Risultato<()> {
    let eliminate = sqlx::query("DELETE FROM peso_corporeo WHERE id = ? AND utente_id = ?")
        .bind(id)
        .bind(utente.id)
        .execute(&stato.db)
        .await?
        .rows_affected();
    if eliminate == 0 {
        return Err(ErroreApi::richiesta_non_valida(format!("Misurazione non trovata: {id}")));
    }
    Ok(())
}

#[cfg(test)]
mod test {
    use super::*;

    fn oggi() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 16).unwrap()
    }

    fn messaggio(testo: Option<&str>) -> String {
        leggi_data(testo, oggi()).unwrap_err().messaggio.into_owned()
    }

    #[test]
    fn date() {
        assert_eq!(leggi_data(Some(" 2026-12-16 "), oggi()).unwrap(), oggi());
        assert_eq!(messaggio(None), "Scegli la data.");
        assert_eq!(messaggio(Some("  ")), "Scegli la data.");
        assert_eq!(messaggio(Some("2026-12-17")), "La data non può essere nel futuro.");
        assert_eq!(messaggio(Some("1899-12-31")), "Data non valida.");
        assert_eq!(messaggio(Some("2026-2-1")), "Data non valida.");
        assert_eq!(messaggio(Some("2026-02-30")), "Data non valida.");
        assert_eq!(messaggio(Some("16/12/2026")), "Data non valida.");
    }

    #[test]
    fn chili() {
        assert_eq!(leggi_kg(Some(72.346)).unwrap(), 72.35);
        assert_eq!(leggi_kg(Some(20.0)).unwrap(), 20.0);
        assert_eq!(leggi_kg(Some(500.0)).unwrap(), 500.0);
        assert_eq!(leggi_kg(Some(19.99)).unwrap_err().messaggio, "Il peso deve essere tra 20 e 500 kg.");
        assert!(leggi_kg(None).is_err());
        assert!(leggi_kg(Some(f64::NAN)).is_err());
    }
}
