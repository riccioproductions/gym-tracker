use serde::Serialize;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tokio::task::AbortHandle;

#[derive(Debug, Clone, Default)]
pub struct Comando {
    pub istanza: Option<String>,
    pub numero: Option<i64>,
    pub endpoint: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "stato", rename_all = "lowercase")]
pub enum Stato {
    Attivo { millisecondi: u64, totale: i32 },
    Scaduto { millisecondi: u64 },
    Fermo,
    Sconosciuto,
}

#[derive(Default)]
struct Recupero {
    generazione: u64,
    fine: Option<Instant>,
    totale: i32,
    comando: Comando,
    compito: Option<AbortHandle>,
}

impl Recupero {
    fn precede(&self, comando: &Comando) -> bool {
        let stessa_istanza = comando.istanza.is_some() && comando.istanza == self.comando.istanza;
        !stessa_istanza || comando.numero > self.comando.numero
    }

    fn interrompi(&mut self) {
        self.fine = None;
        if let Some(compito) = self.compito.take() {
            compito.abort();
        }
    }
}

#[derive(Default)]
pub struct Registro {
    utenti: HashMap<i64, Recupero>,
    ultima_generazione: u64,
}

impl Registro {
    pub fn avvia(&mut self, utente_id: i64, ora: Instant, durata: Duration, totale: i32, comando: Comando) -> Option<u64> {
        let recupero = self.utenti.entry(utente_id).or_default();
        if !recupero.precede(&comando) {
            return None;
        }
        recupero.interrompi();
        self.ultima_generazione += 1;
        recupero.generazione = self.ultima_generazione;
        recupero.fine = Some(ora + durata);
        recupero.totale = totale;
        recupero.comando = comando;
        Some(recupero.generazione)
    }

    pub fn associa(&mut self, utente_id: i64, generazione: u64, compito: AbortHandle) {
        match self.utenti.get_mut(&utente_id).filter(|r| r.generazione == generazione) {
            Some(recupero) => recupero.compito = Some(compito),
            None => compito.abort(),
        }
    }

    pub fn ferma(&mut self, utente_id: i64, comando: Comando) {
        let recupero = self.utenti.entry(utente_id).or_default();
        let estraneo = comando.numero.is_none() && comando.endpoint.is_some() && comando.endpoint != recupero.comando.endpoint;
        if estraneo || !recupero.precede(&comando) {
            return;
        }
        recupero.interrompi();
        recupero.comando = comando;
    }

    pub fn riprendi(&mut self, utente_id: i64, ora: Instant, endpoint: Option<String>) -> Stato {
        let Some(recupero) = self.utenti.get_mut(&utente_id) else { return Stato::Sconosciuto };
        let Some(fine) = recupero.fine else { return Stato::Fermo };
        if fine <= ora {
            return Stato::Scaduto { millisecondi: (ora - fine).as_millis() as u64 };
        }
        if endpoint.is_some() {
            recupero.comando.endpoint = endpoint;
        }
        Stato::Attivo { millisecondi: (fine - ora).as_millis() as u64, totale: recupero.totale }
    }

    pub fn concludi(&mut self, utente_id: i64, generazione: u64) -> Option<String> {
        let recupero = self.utenti.get_mut(&utente_id).filter(|r| r.generazione == generazione && r.fine.is_some())?;
        recupero.compito = None;
        recupero.comando.endpoint.clone()
    }

    pub fn dissocia(&mut self, utente_id: i64, endpoint: &str) {
        if let Some(recupero) = self.utenti.get_mut(&utente_id) {
            if recupero.comando.endpoint.as_deref() == Some(endpoint) {
                recupero.comando.endpoint = None;
            }
        }
    }

    pub fn dimentica(&mut self, utente_id: i64) {
        if let Some(mut recupero) = self.utenti.remove(&utente_id) {
            recupero.interrompi();
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;

    const UTENTE: i64 = 7;

    fn da(istanza: &str, numero: i64) -> Comando {
        Comando { istanza: Some(istanza.into()), numero: Some(numero), endpoint: Some(format!("https://{istanza}")) }
    }

    fn s(secondi: u64) -> Duration {
        Duration::from_secs(secondi)
    }

    fn attivo(secondi: u64, totale: i32) -> Stato {
        Stato::Attivo { millisecondi: secondi * 1000, totale }
    }

    #[test]
    fn la_seconda_istanza_riprende_lo_stesso_recupero() {
        let (mut r, t) = (Registro::default(), Instant::now());
        let g = r.avvia(UTENTE, t, s(180), 180, da("a", 1)).unwrap();
        assert_eq!(r.riprendi(UTENTE, t + s(30), Some("https://b".into())), attivo(150, 180));
        assert_eq!(r.concludi(UTENTE, g).as_deref(), Some("https://b"));
    }

    #[test]
    fn chi_non_ha_le_notifiche_non_le_toglie_agli_altri() {
        let (mut r, t) = (Registro::default(), Instant::now());
        let g = r.avvia(UTENTE, t, s(180), 180, da("a", 1)).unwrap();
        r.riprendi(UTENTE, t, None);
        assert_eq!(r.concludi(UTENTE, g).as_deref(), Some("https://a"));
    }

    #[test]
    fn la_riduzione_vale_per_tutte_le_istanze() {
        let (mut r, t) = (Registro::default(), Instant::now());
        let vecchia = r.avvia(UTENTE, t, s(180), 180, da("a", 1)).unwrap();
        r.avvia(UTENTE, t + s(5), s(55), 60, da("a", 2)).unwrap();
        assert_eq!(r.concludi(UTENTE, vecchia), None);
        assert_eq!(r.riprendi(UTENTE, t + s(20), Some("https://b".into())), attivo(40, 60));
        assert_eq!(r.riprendi(UTENTE, t + s(70), Some("https://b".into())), Stato::Scaduto { millisecondi: 10_000 });
    }

    #[test]
    fn le_richieste_arrivate_in_ritardo_sono_ignorate() {
        let (mut r, t) = (Registro::default(), Instant::now());
        r.avvia(UTENTE, t, s(60), 60, da("a", 2)).unwrap();
        assert_eq!(r.avvia(UTENTE, t, s(180), 180, da("a", 1)), None);
        r.ferma(UTENTE, da("a", 1));
        assert_eq!(r.riprendi(UTENTE, t, None), attivo(60, 60));
        r.ferma(UTENTE, da("a", 4));
        assert_eq!(r.avvia(UTENTE, t, s(60), 60, da("a", 3)), None);
        assert_eq!(r.riprendi(UTENTE, t, None), Stato::Fermo);
    }

    #[test]
    fn fermare_annulla_da_qualsiasi_istanza() {
        let (mut r, t) = (Registro::default(), Instant::now());
        let g = r.avvia(UTENTE, t, s(180), 180, da("a", 9)).unwrap();
        r.ferma(UTENTE, da("b", 1));
        assert_eq!(r.concludi(UTENTE, g), None);
        assert_eq!(r.riprendi(UTENTE, t, None), Stato::Fermo);
    }

    #[test]
    fn una_versione_precedente_non_annulla_il_recupero_altrui() {
        let (mut r, t) = (Registro::default(), Instant::now());
        r.avvia(UTENTE, t, s(180), 180, da("a", 1)).unwrap();
        let endpoint = |e: &str| Comando { endpoint: Some(e.into()), ..Comando::default() };
        r.ferma(UTENTE, endpoint("https://b"));
        assert_eq!(r.riprendi(UTENTE, t, None), attivo(180, 180));
        r.ferma(UTENTE, endpoint("https://a"));
        assert_eq!(r.riprendi(UTENTE, t, None), Stato::Fermo);
    }

    #[test]
    fn disattivare_le_notifiche_lascia_il_timer_senza_avviso() {
        let (mut r, t) = (Registro::default(), Instant::now());
        let g = r.avvia(UTENTE, t, s(180), 180, da("a", 1)).unwrap();
        r.dissocia(UTENTE, "https://b");
        r.dissocia(UTENTE, "https://a");
        assert_eq!(r.concludi(UTENTE, g), None);
        assert_eq!(r.riprendi(UTENTE, t, None), attivo(180, 180));
    }

    #[test]
    fn gli_utenti_restano_separati() {
        let (mut r, t) = (Registro::default(), Instant::now());
        r.avvia(UTENTE, t, s(180), 180, da("a", 1)).unwrap();
        assert_eq!(r.riprendi(8, t, Some("https://b".into())), Stato::Sconosciuto);
        r.dimentica(UTENTE);
        assert_eq!(r.riprendi(UTENTE, t, None), Stato::Sconosciuto);
    }

    #[tokio::test]
    async fn un_nuovo_recupero_interrompe_il_compito_precedente() {
        let (mut r, t) = (Registro::default(), Instant::now());
        let compito = tokio::spawn(std::future::pending::<()>());
        let g = r.avvia(UTENTE, t, s(180), 180, da("a", 1)).unwrap();
        r.associa(UTENTE, g, compito.abort_handle());
        r.avvia(UTENTE, t, s(60), 60, da("b", 1)).unwrap();
        assert!(compito.await.unwrap_err().is_cancelled());
        let orfano = tokio::spawn(std::future::pending::<()>());
        r.associa(UTENTE, g, orfano.abort_handle());
        assert!(orfano.await.unwrap_err().is_cancelled());
    }
}
