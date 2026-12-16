use crate::stato::StatoApp;
use axum::extract::State;
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE, HOST};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};

const SEGNAPOSTO: &str = "__BASE_URL__";

pub async fn pagina(State(stato): State<StatoApp>, intestazioni: HeaderMap) -> Response {
    let Some(modello) = &stato.pagina else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let base = if stato.url_pubblico.is_empty() {
        base_da_richiesta(&intestazioni)
    } else {
        stato.url_pubblico.to_string()
    };
    (
        [(CONTENT_TYPE, "text/html;charset=UTF-8"), (CACHE_CONTROL, "no-cache")],
        modello.replace(SEGNAPOSTO, &escape_html(&base)),
    )
        .into_response()
}

fn primo_valore<'a>(intestazioni: &'a HeaderMap, nome: &str) -> Option<&'a str> {
    intestazioni
        .get(nome)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(str::trim)
        .filter(|v| !v.is_empty())
}

fn base_da_richiesta(intestazioni: &HeaderMap) -> String {
    let schema = primo_valore(intestazioni, "x-forwarded-proto").unwrap_or("http");
    let host = primo_valore(intestazioni, "x-forwarded-host")
        .or_else(|| primo_valore(intestazioni, HOST.as_str()))
        .unwrap_or("localhost");
    format!("{schema}://{host}")
}

fn escape_html(testo: &str) -> String {
    let mut esito = String::with_capacity(testo.len());
    for c in testo.chars() {
        match c {
            '&' => esito.push_str("&amp;"),
            '<' => esito.push_str("&lt;"),
            '>' => esito.push_str("&gt;"),
            '"' => esito.push_str("&quot;"),
            '\'' => esito.push_str("&#39;"),
            _ => esito.push(c),
        }
    }
    esito
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn usa_intestazioni_inoltrate() {
        let mut h = HeaderMap::new();
        h.insert(HOST, "gym_backend:8080".parse().unwrap());
        h.insert("x-forwarded-proto", "https".parse().unwrap());
        h.insert("x-forwarded-host", "gym.esempio.it, proxy".parse().unwrap());
        assert_eq!(base_da_richiesta(&h), "https://gym.esempio.it");
    }

    #[test]
    fn senza_proxy_usa_host() {
        let mut h = HeaderMap::new();
        h.insert(HOST, "localhost:8081".parse().unwrap());
        assert_eq!(base_da_richiesta(&h), "http://localhost:8081");
    }

    #[test]
    fn esegue_escape() {
        assert_eq!(escape_html(r#"a&b<"'>"#), "a&amp;b&lt;&quot;&#39;&gt;");
    }
}
