use crate::errore::ErroreApi;
use axum::http::StatusCode;
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const FINESTRA: Duration = Duration::from_secs(15 * 60);
const SOGLIA_PULIZIA: usize = 5000;

#[derive(Default)]
pub struct LimitatoreTentativi {
    falliti: Mutex<HashMap<String, VecDeque<Instant>>>,
}

impl LimitatoreTentativi {
    pub fn verifica(&self, chiave: &str, massimo: usize) -> Result<(), ErroreApi> {
        let mut mappa = self.falliti.lock().unwrap();
        let recenti = mappa.get_mut(chiave).map(pota).unwrap_or(0);
        if recenti >= massimo {
            return Err(ErroreApi::nuovo(
                StatusCode::TOO_MANY_REQUESTS,
                "Troppi tentativi. Riprova tra qualche minuto.",
            ));
        }
        Ok(())
    }

    pub fn fallito(&self, chiave: &str) {
        let mut mappa = self.falliti.lock().unwrap();
        if mappa.len() > SOGLIA_PULIZIA {
            mappa.retain(|_, tentativi| pota(tentativi) > 0);
        }
        mappa.entry(chiave.to_string()).or_default().push_back(Instant::now());
    }

    pub fn azzera(&self, chiave: &str) {
        self.falliti.lock().unwrap().remove(chiave);
    }
}

fn pota(tentativi: &mut VecDeque<Instant>) -> usize {
    let ora = Instant::now();
    while tentativi.front().is_some_and(|t| ora.duration_since(*t) > FINESTRA) {
        tentativi.pop_front();
    }
    tentativi.len()
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn blocca_dopo_il_massimo() {
        let l = LimitatoreTentativi::default();
        for _ in 0..3 {
            assert!(l.verifica("k", 3).is_ok());
            l.fallito("k");
        }
        let errore = l.verifica("k", 3).unwrap_err();
        assert_eq!(errore.stato, StatusCode::TOO_MANY_REQUESTS);
        assert!(l.verifica("altra", 3).is_ok());
    }

    #[test]
    fn azzera_sblocca() {
        let l = LimitatoreTentativi::default();
        l.fallito("k");
        l.azzera("k");
        assert!(l.verifica("k", 1).is_ok());
    }
}
