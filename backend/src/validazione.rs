use crate::errore::{ErroreApi, Risultato};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

pub fn obbligatorio(valore: &Option<String>, messaggio: &'static str) -> Risultato<()> {
    match valore {
        Some(v) if !v.trim().is_empty() => Ok(()),
        _ => Err(ErroreApi::richiesta_non_valida(messaggio)),
    }
}

pub fn lunghezza_massima(valore: &Option<String>, massimo: usize, messaggio: &'static str) -> Risultato<()> {
    match valore {
        Some(v) if v.encode_utf16().count() > massimo => Err(ErroreApi::richiesta_non_valida(messaggio)),
        _ => Ok(()),
    }
}

pub fn intervallo<T: PartialOrd>(
    valore: Option<T>,
    minimo: T,
    massimo: T,
    sotto: &'static str,
    sopra: &'static str,
) -> Risultato<()> {
    match valore {
        Some(v) if v < minimo => Err(ErroreApi::richiesta_non_valida(sotto)),
        Some(v) if v > massimo => Err(ErroreApi::richiesta_non_valida(sopra)),
        _ => Ok(()),
    }
}

pub fn presente<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

fn in_intero<T: TryFrom<i64>>(valore: Value) -> Result<Option<T>, &'static str> {
    let numero = match valore {
        Value::Null => return Ok(None),
        Value::Number(n) => match n.as_i64() {
            Some(i) => i,
            None => n.as_f64().filter(|f| f.is_finite() && f.abs() < 9.2e18).ok_or("numero fuori intervallo")?.trunc() as i64,
        },
        Value::String(s) if s.trim().is_empty() => return Ok(None),
        Value::String(s) => s.trim().parse::<i64>().map_err(|_| "non è un intero")?,
        _ => return Err("non è un intero"),
    };
    T::try_from(numero).map(Some).map_err(|_| "numero fuori intervallo")
}

fn in_decimale(valore: Value) -> Result<Option<f64>, &'static str> {
    match valore {
        Value::Null => Ok(None),
        Value::Number(n) => n.as_f64().map(Some).ok_or("non è un numero"),
        Value::String(s) if s.trim().is_empty() => Ok(None),
        Value::String(s) => s.trim().parse::<f64>().map(Some).map_err(|_| "non è un numero"),
        _ => Err("non è un numero"),
    }
}

fn in_booleano(valore: Value) -> Result<Option<bool>, &'static str> {
    match valore {
        Value::Null => Ok(None),
        Value::Bool(b) => Ok(Some(b)),
        Value::Number(n) => Ok(Some(n.as_f64() != Some(0.0))),
        Value::String(s) if s.trim().is_empty() => Ok(None),
        Value::String(s) if s.trim().eq_ignore_ascii_case("true") => Ok(Some(true)),
        Value::String(s) if s.trim().eq_ignore_ascii_case("false") => Ok(Some(false)),
        _ => Err("non è un booleano"),
    }
}

fn in_testo(valore: Value) -> Result<Option<String>, &'static str> {
    match valore {
        Value::Null => Ok(None),
        Value::String(s) => Ok(Some(s)),
        Value::Number(n) => Ok(Some(n.to_string())),
        Value::Bool(b) => Ok(Some(b.to_string())),
        _ => Err("non è un testo"),
    }
}

fn leggi<'de, D: Deserializer<'de>, T>(d: D, converti: fn(Value) -> Result<Option<T>, &'static str>) -> Result<Option<T>, D::Error> {
    converti(Value::deserialize(d)?).map_err(D::Error::custom)
}

pub fn intero<'de, D: Deserializer<'de>, T: TryFrom<i64>>(d: D) -> Result<Option<T>, D::Error> {
    leggi(d, in_intero::<T>)
}

pub fn decimale<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    leggi(d, in_decimale)
}

pub fn testo<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    leggi(d, in_testo)
}

pub fn booleano_presente<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Option<bool>>, D::Error> {
    leggi(d, in_booleano).map(Some)
}

pub fn lista_interi<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Vec<Option<i64>>>, D::Error> {
    match Value::deserialize(d)? {
        Value::Null => Ok(None),
        Value::Array(valori) => valori
            .into_iter()
            .map(|v| in_intero::<i64>(v).map_err(D::Error::custom))
            .collect::<Result<Vec<_>, _>>()
            .map(Some),
        _ => Err(D::Error::custom("non è un elenco")),
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use serde_json::json;

    #[test]
    fn conversioni_come_jackson() {
        assert_eq!(in_intero::<i32>(json!("5")), Ok(Some(5)));
        assert_eq!(in_intero::<i32>(json!(5.7)), Ok(Some(5)));
        assert_eq!(in_intero::<i32>(json!("")), Ok(None));
        assert!(in_intero::<i32>(json!(true)).is_err());
        assert!(in_intero::<i32>(json!(3_000_000_000i64)).is_err());
        assert_eq!(in_decimale(json!("12.5")), Ok(Some(12.5)));
        assert_eq!(in_booleano(json!("true")), Ok(Some(true)));
        assert_eq!(in_booleano(json!(1)), Ok(Some(true)));
        assert_eq!(in_booleano(json!(0)), Ok(Some(false)));
        assert!(in_booleano(json!("forse")).is_err());
        assert_eq!(in_testo(json!(123)), Ok(Some("123".into())));
        assert!(in_testo(json!({})).is_err());
    }

    #[derive(Deserialize)]
    struct Prova {
        #[serde(default, deserialize_with = "presente")]
        campo: Option<Option<bool>>,
    }

    #[test]
    fn distingue_assente_da_null() {
        let p = |s| serde_json::from_str::<Prova>(s).unwrap().campo;
        assert_eq!(p("{}"), None);
        assert_eq!(p(r#"{"campo":null}"#), Some(None));
        assert_eq!(p(r#"{"campo":true}"#), Some(Some(true)));
    }

    #[test]
    fn controlla_i_limiti() {
        assert!(obbligatorio(&Some("  ".into()), "x").is_err());
        assert!(obbligatorio(&None, "x").is_err());
        assert!(lunghezza_massima(&Some("é".repeat(100)), 100, "x").is_ok());
        assert!(lunghezza_massima(&Some("a".repeat(101)), 100, "x").is_err());
        assert!(intervallo(Some(0), 1, 100, "sotto", "sopra").unwrap_err().messaggio == "sotto");
        assert!(intervallo(Some(1000.5), 0.0, 1000.0, "sotto", "sopra").unwrap_err().messaggio == "sopra");
        assert!(intervallo::<i32>(None, 1, 100, "sotto", "sopra").is_ok());
    }
}
