use crate::config::Config;
use crate::errore::{ErroreApi, Risultato};
use crate::estrattori::Json;
use crate::sicurezza::UtenteAutenticato;
use crate::stato::StatoApp;
use crate::validazione::{intero, testo};
use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes128Gcm, Nonce};
use axum::body::Bytes;
use axum::extract::State;
use axum::routing::{get, post};
use axum::Router;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use hkdf::Hkdf;
use p256::ecdh::diffie_hellman;
use p256::ecdsa::signature::Signer;
use p256::ecdsa::{Signature, SigningKey};
use p256::elliptic_curve::rand_core::OsRng;
use p256::elliptic_curve::sec1::ToEncodedPoint;
use p256::{PublicKey, SecretKey};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::Sha256;
use sqlx::{FromRow, MySqlPool};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::task::AbortHandle;

const HOST_AMMESSI: [&str; 4] =
    ["fcm.googleapis.com", "push.services.mozilla.com", "push.apple.com", "notify.windows.com"];
const PAYLOAD: &str = r#"{"titolo":"Recupero terminato","corpo":"Puoi iniziare la serie successiva."}"#;
const TUTTI: &str = "*";
const TTL: u32 = 2_419_200;
const DIMENSIONE_RECORD: u32 = 4096;

struct Vapid {
    firma: SigningKey,
    configurata: String,
    pubblica: String,
    soggetto: String,
}

pub struct ServizioNotifiche {
    vapid: Option<Vapid>,
    db: MySqlPool,
    client: reqwest::Client,
    programmati: Mutex<HashMap<String, (u64, AbortHandle)>>,
    generazione: AtomicU64,
}

fn decodifica(testo: &str) -> Option<Vec<u8>> {
    let normalizzato: String =
        testo.trim().trim_end_matches('=').chars().map(|c| match c { '+' => '-', '/' => '_', c => c }).collect();
    URL_SAFE_NO_PAD.decode(normalizzato).ok()
}

fn carica_vapid(testo_pubblica: &str, privata: &str, soggetto: &str) -> Result<Vapid, String> {
    let pubblica = decodifica(testo_pubblica)
        .filter(|b| PublicKey::from_sec1_bytes(b).is_ok() && b.len() == 65)
        .ok_or("chiave pubblica VAPID non valida")?;
    let firma = decodifica(privata)
        .and_then(|b| SigningKey::from_slice(&b).ok())
        .ok_or("chiave privata VAPID non valida")?;
    Ok(Vapid {
        firma,
        configurata: testo_pubblica.trim().to_owned(),
        pubblica: URL_SAFE_NO_PAD.encode(pubblica),
        soggetto: soggetto.to_owned(),
    })
}

impl ServizioNotifiche {
    pub fn nuovo(config: &Config, db: MySqlPool) -> Result<Self, reqwest::Error> {
        let vapid = if config.push_pubblica.is_empty() || config.push_privata.is_empty() {
            tracing::warn!("Notifiche push NON configurate: mancano le chiavi VAPID (GYM_PUSH_PUBBLICA / GYM_PUSH_PRIVATA)");
            None
        } else {
            match carica_vapid(&config.push_pubblica, &config.push_privata, &config.push_soggetto) {
                Ok(v) => Some(v),
                Err(e) => {
                    tracing::error!("Notifiche push disattivate: {e}");
                    None
                }
            }
        };
        Ok(Self {
            vapid,
            db,
            client: reqwest::Client::builder().timeout(Duration::from_secs(30)).build()?,
            programmati: Mutex::new(HashMap::new()),
            generazione: AtomicU64::new(0),
        })
    }

    pub fn programma(self: &Arc<Self>, utente_id: i64, secondi: i32, endpoint: Option<String>) {
        if self.vapid.is_none() {
            return;
        }
        self.annulla(utente_id, endpoint.as_deref());
        let attesa = Duration::from_secs(secondi.clamp(1, 1800) as u64);
        let chiave = chiave(utente_id, endpoint.as_deref());
        let generazione = self.generazione.fetch_add(1, Ordering::Relaxed);
        let servizio = Arc::clone(self);
        let mut programmati = self.programmati.lock().unwrap();
        let chiave_task = chiave.clone();
        let compito = tokio::spawn(async move {
            tokio::time::sleep(attesa).await;
            {
                let mut programmati = servizio.programmati.lock().unwrap();
                if programmati.get(&chiave_task).is_some_and(|(g, _)| *g == generazione) {
                    programmati.remove(&chiave_task);
                }
            }
            servizio.invia(utente_id, endpoint.as_deref()).await;
        });
        programmati.insert(chiave, (generazione, compito.abort_handle()));
    }

    pub fn annulla(&self, utente_id: i64, endpoint: Option<&str>) {
        if let Some((_, compito)) = self.programmati.lock().unwrap().remove(&chiave(utente_id, endpoint)) {
            compito.abort();
        }
    }

    pub fn annulla_tutti(&self, utente_id: i64) {
        let prefisso = format!("{utente_id}|");
        self.programmati.lock().unwrap().retain(|k, (_, compito)| {
            if k.starts_with(&prefisso) {
                compito.abort();
                false
            } else {
                true
            }
        });
    }

    async fn invia(&self, utente_id: i64, endpoint: Option<&str>) {
        let Some(vapid) = &self.vapid else { return };
        let tutte = match sqlx::query_as::<_, Sottoscrizione>(
            "SELECT id, endpoint, p256dh, auth FROM push_sottoscrizione WHERE utente_id = ? ORDER BY id",
        )
        .bind(utente_id)
        .fetch_all(&self.db)
        .await
        {
            Ok(t) => t,
            Err(e) => {
                tracing::warn!("Invio push fallito (utente {utente_id}): {e}");
                return;
            }
        };
        let mirate: Vec<&Sottoscrizione> = match endpoint.filter(|e| !e.trim().is_empty()) {
            Some(e) => tutte.iter().filter(|s| s.endpoint == e).collect(),
            None => Vec::new(),
        };
        let destinatari: Vec<&Sottoscrizione> = if mirate.is_empty() { tutte.iter().collect() } else { mirate };
        for s in destinatari {
            match self.invia_a(vapid, s).await {
                Ok(stato) => {
                    tracing::info!("Push inviata (utente {utente_id}): risposta del servizio {stato}");
                    if stato == 404 || stato == 410 {
                        if let Err(e) = sqlx::query("DELETE FROM push_sottoscrizione WHERE id = ?").bind(s.id).execute(&self.db).await {
                            tracing::warn!("Rimozione sottoscrizione scaduta fallita: {e}");
                        }
                    }
                }
                Err(e) => tracing::warn!("Invio push fallito (utente {utente_id}): {e}"),
            }
        }
    }

    async fn invia_a(&self, vapid: &Vapid, s: &Sottoscrizione) -> Result<u16, String> {
        let ua = decodifica(&s.p256dh).ok_or("p256dh non valida")?;
        let auth = decodifica(&s.auth).ok_or("auth non valida")?;
        let mut salt = [0u8; 16];
        rand::fill(&mut salt);
        let corpo = cifra(PAYLOAD.as_bytes(), &ua, &auth, &SecretKey::random(&mut OsRng), salt)?;
        let autorizzazione = intestazione_vapid(vapid, &s.endpoint, chrono::Utc::now().timestamp() + 12 * 3600)?;
        let risposta = self
            .client
            .post(&s.endpoint)
            .header("TTL", TTL.to_string())
            .header("Urgency", "high")
            .header("Content-Type", "application/octet-stream")
            .header("Content-Encoding", "aes128gcm")
            .header("Authorization", autorizzazione)
            .body(corpo)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        Ok(risposta.status().as_u16())
    }
}

fn chiave(utente_id: i64, endpoint: Option<&str>) -> String {
    match endpoint.filter(|e| !e.trim().is_empty()) {
        Some(e) => format!("{utente_id}|{e}"),
        None => format!("{utente_id}|{TUTTI}"),
    }
}

fn cifra(payload: &[u8], ua_pubblica: &[u8], auth: &[u8], segreta: &SecretKey, salt: [u8; 16]) -> Result<Vec<u8>, String> {
    if ua_pubblica.len() != 65 {
        return Err("p256dh non valida".into());
    }
    let ua = PublicKey::from_sec1_bytes(ua_pubblica).map_err(|_| "p256dh non valida")?;
    let mia = segreta.public_key().to_encoded_point(false);
    let condiviso = diffie_hellman(segreta.to_nonzero_scalar(), ua.as_affine());

    let mut info = b"WebPush: info\0".to_vec();
    info.extend_from_slice(ua_pubblica);
    info.extend_from_slice(mia.as_bytes());
    let mut ikm = [0u8; 32];
    Hkdf::<Sha256>::new(Some(auth), condiviso.raw_secret_bytes())
        .expand(&info, &mut ikm)
        .map_err(|e| e.to_string())?;

    let hk = Hkdf::<Sha256>::new(Some(&salt), &ikm);
    let mut cek = [0u8; 16];
    let mut nonce = [0u8; 12];
    hk.expand(b"Content-Encoding: aes128gcm\0", &mut cek).map_err(|e| e.to_string())?;
    hk.expand(b"Content-Encoding: nonce\0", &mut nonce).map_err(|e| e.to_string())?;

    let mut testo = payload.to_vec();
    testo.push(2);
    let cifrato = Aes128Gcm::new_from_slice(&cek)
        .map_err(|e| e.to_string())?
        .encrypt(Nonce::from_slice(&nonce), testo.as_slice())
        .map_err(|e| e.to_string())?;

    let mut corpo = Vec::with_capacity(16 + 4 + 1 + 65 + cifrato.len());
    corpo.extend_from_slice(&salt);
    corpo.extend_from_slice(&DIMENSIONE_RECORD.to_be_bytes());
    corpo.push(mia.as_bytes().len() as u8);
    corpo.extend_from_slice(mia.as_bytes());
    corpo.extend_from_slice(&cifrato);
    Ok(corpo)
}

fn origine(endpoint: &str) -> Option<String> {
    let (schema, resto) = endpoint.split_once("://")?;
    let autorita = resto.split(['/', '?', '#']).next()?;
    let autorita = autorita.rsplit_once('@').map_or(autorita, |(_, h)| h);
    Some(format!("{schema}://{autorita}"))
}

fn intestazione_vapid(vapid: &Vapid, endpoint: &str, scadenza: i64) -> Result<String, String> {
    let aud = origine(endpoint).ok_or("endpoint non valido")?;
    let testata = URL_SAFE_NO_PAD.encode(r#"{"typ":"JWT","alg":"ES256"}"#);
    let dichiarazioni = URL_SAFE_NO_PAD.encode(json!({"aud": aud, "exp": scadenza, "sub": vapid.soggetto}).to_string());
    let da_firmare = format!("{testata}.{dichiarazioni}");
    let firma: Signature = vapid.firma.sign(da_firmare.as_bytes());
    Ok(format!("vapid t={da_firmare}.{}, k={}", URL_SAFE_NO_PAD.encode(firma.to_bytes()), vapid.pubblica))
}

fn host_di(endpoint: &str) -> Option<(String, String)> {
    if endpoint.chars().any(|c| c.is_whitespace() || c.is_control() || "<>\"{}|\\^`".contains(c)) {
        return None;
    }
    let Some(fine) = endpoint.find([':', '/', '?', '#']).filter(|&i| endpoint[i..].starts_with(':')) else {
        return Some((String::new(), String::new()));
    };
    let (schema, resto) = (&endpoint[..fine], &endpoint[fine + 1..]);
    let mut caratteri = schema.chars();
    if !caratteri.next()?.is_ascii_alphabetic() || !caratteri.all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)) {
        return None;
    }
    let Some(resto) = resto.strip_prefix("//") else { return Some((schema.to_owned(), String::new())) };
    let autorita = resto.split(['/', '?', '#']).next().unwrap_or_default();
    let autorita = autorita.rsplit_once('@').map_or(autorita, |(_, h)| h);
    let host = match autorita.rsplit_once(':') {
        Some((h, porta)) if porta.chars().all(|c| c.is_ascii_digit()) => h,
        Some(_) => "",
        None => autorita,
    };
    let valido = !host.is_empty()
        && host.split('.').all(|l| {
            !l.is_empty() && !l.starts_with('-') && !l.ends_with('-') && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        });
    Some((schema.to_owned(), if valido { host.to_lowercase() } else { String::new() }))
}

fn controlla_endpoint(endpoint: Option<&str>) -> Risultato<()> {
    let non_valida = || ErroreApi::richiesta_non_valida("Sottoscrizione non valida");
    let endpoint = endpoint.filter(|e| !e.trim().is_empty() && e.encode_utf16().count() <= 600).ok_or_else(non_valida)?;
    let (schema, host) = host_di(endpoint).ok_or_else(non_valida)?;
    let ammesso = HOST_AMMESSI.iter().any(|a| host == *a || host.ends_with(&format!(".{a}")));
    if schema != "https" || !ammesso {
        return Err(ErroreApi::richiesta_non_valida("Servizio di notifica non supportato"));
    }
    Ok(())
}

fn chiave_valida(valore: &Option<String>, massimo: usize) -> bool {
    valore.as_deref().is_some_and(|v| !v.trim().is_empty() && v.encode_utf16().count() <= massimo)
}

#[derive(FromRow)]
struct Sottoscrizione {
    id: i64,
    endpoint: String,
    p256dh: String,
    auth: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct CorpoSottoscrizione {
    #[serde(deserialize_with = "testo")]
    endpoint: Option<String>,
    #[serde(deserialize_with = "testo")]
    p256dh: Option<String>,
    #[serde(deserialize_with = "testo")]
    auth: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Dispositivo {
    #[serde(deserialize_with = "testo")]
    endpoint: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Recupero {
    #[serde(deserialize_with = "intero")]
    secondi: Option<i32>,
    #[serde(deserialize_with = "testo")]
    endpoint: Option<String>,
}

#[derive(Serialize)]
struct Diagnostica {
    configurato: bool,
    dispositivi: i64,
}

pub fn router() -> Router<StatoApp> {
    Router::new()
        .route("/push/chiave", get(chiave_pubblica))
        .route("/push/sottoscrizione", post(sottoscrivi).delete(rimuovi))
        .route("/push/recupero", post(programma).delete(annulla))
        .route("/push/prova", post(prova))
}

async fn chiave_pubblica(State(stato): State<StatoApp>, _: UtenteAutenticato) -> Json<serde_json::Value> {
    let chiave = stato.notifiche.vapid.as_ref().map_or("", |v| v.configurata.as_str());
    Json(json!({ "chiave": chiave }))
}

async fn sottoscrivi(
    State(stato): State<StatoApp>,
    utente: UtenteAutenticato,
    Json(s): Json<CorpoSottoscrizione>,
) -> Risultato<()> {
    controlla_endpoint(s.endpoint.as_deref())?;
    if !chiave_valida(&s.p256dh, 200) || !chiave_valida(&s.auth, 100) {
        return Err(ErroreApi::richiesta_non_valida("Sottoscrizione non valida"));
    }
    let mut tx = stato.db.begin().await?;
    let esistente = sqlx::query_scalar::<_, i64>("SELECT id FROM push_sottoscrizione WHERE endpoint = ? FOR UPDATE")
        .bind(&s.endpoint)
        .fetch_optional(&mut *tx)
        .await?;
    match esistente {
        Some(id) => sqlx::query("UPDATE push_sottoscrizione SET utente_id = ?, p256dh = ?, auth = ? WHERE id = ?")
            .bind(utente.id)
            .bind(&s.p256dh)
            .bind(&s.auth)
            .bind(id),
        None => sqlx::query("INSERT INTO push_sottoscrizione (auth, endpoint, p256dh, utente_id) VALUES (?, ?, ?, ?)")
            .bind(&s.auth)
            .bind(&s.endpoint)
            .bind(&s.p256dh)
            .bind(utente.id),
    }
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

async fn rimuovi(State(stato): State<StatoApp>, utente: UtenteAutenticato, Json(d): Json<Dispositivo>) -> Risultato<()> {
    if let Some(endpoint) = d.endpoint.filter(|e| !e.trim().is_empty()) {
        sqlx::query("DELETE FROM push_sottoscrizione WHERE endpoint = ? AND utente_id = ?")
            .bind(endpoint)
            .bind(utente.id)
            .execute(&stato.db)
            .await?;
    }
    Ok(())
}

async fn programma(State(stato): State<StatoApp>, utente: UtenteAutenticato, Json(r): Json<Recupero>) -> Risultato<()> {
    let secondi = r.secondi.ok_or_else(|| ErroreApi::richiesta_non_valida("Dati non validi."))?;
    stato.notifiche.programma(utente.id, secondi, r.endpoint);
    Ok(())
}

async fn annulla(State(stato): State<StatoApp>, utente: UtenteAutenticato, corpo: Bytes) -> Risultato<()> {
    let dispositivo = if corpo.iter().all(u8::is_ascii_whitespace) {
        None
    } else {
        serde_json::from_slice::<Option<Dispositivo>>(&corpo)
            .map_err(|_| ErroreApi::richiesta_non_valida("Dati non validi."))?
    };
    match dispositivo.and_then(|d| d.endpoint).filter(|e| !e.trim().is_empty()) {
        Some(endpoint) => stato.notifiche.annulla(utente.id, Some(&endpoint)),
        None => stato.notifiche.annulla_tutti(utente.id),
    }
    Ok(())
}

async fn prova(State(stato): State<StatoApp>, utente: UtenteAutenticato) -> Risultato<Json<Diagnostica>> {
    let dispositivi = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM push_sottoscrizione WHERE utente_id = ?")
        .bind(utente.id)
        .fetch_one(&stato.db)
        .await?;
    let configurato = stato.notifiche.vapid.is_some();
    if configurato && dispositivi > 0 {
        stato.notifiche.programma(utente.id, 10, None);
    }
    Ok(Json(Diagnostica { configurato, dispositivi }))
}

#[cfg(test)]
mod test {
    use super::*;
    use p256::ecdsa::signature::Verifier;
    use p256::ecdsa::VerifyingKey;

    fn b64(testo: &str) -> Vec<u8> {
        decodifica(testo).unwrap()
    }

    #[test]
    fn vettore_rfc_8291() {
        let segreta = SecretKey::from_slice(&b64("yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw")).unwrap();
        let ua = b64("BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4");
        let auth = b64("BTBZMqHH6r4Tts7J_aSIgg");
        let salt: [u8; 16] = b64("DGv6ra1nlYgDCS1FRnbzlw").try_into().unwrap();
        let corpo = cifra(b"When I grow up, I want to be a watermelon", &ua, &auth, &segreta, salt).unwrap();
        assert_eq!(
            URL_SAFE_NO_PAD.encode(corpo),
            "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPTpK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_Qulcy4a-fN"
        );
    }

    #[test]
    fn jwt_vapid_firmato() {
        let segreta = SecretKey::random(&mut OsRng);
        let pubblica = segreta.public_key().to_encoded_point(false);
        let vapid = carica_vapid(
            &URL_SAFE_NO_PAD.encode(pubblica.as_bytes()),
            &base64::engine::general_purpose::STANDARD.encode(segreta.to_bytes()),
            "mailto:a@b.it",
        )
        .unwrap();
        let testata = intestazione_vapid(&vapid, "https://fcm.googleapis.com/fcm/send/abc", 1_000).unwrap();
        let (t, k) = testata.strip_prefix("vapid t=").unwrap().split_once(", k=").unwrap();
        assert_eq!(k, URL_SAFE_NO_PAD.encode(pubblica.as_bytes()));
        let (firmato, firma) = t.rsplit_once('.').unwrap();
        let dichiarazioni: serde_json::Value =
            serde_json::from_slice(&b64(firmato.split_once('.').unwrap().1)).unwrap();
        assert_eq!(dichiarazioni, json!({"aud": "https://fcm.googleapis.com", "exp": 1000, "sub": "mailto:a@b.it"}));
        let firma = Signature::from_slice(&b64(firma)).unwrap();
        assert!(VerifyingKey::from(segreta.public_key()).verify(firmato.as_bytes(), &firma).is_ok());
    }

    #[test]
    fn endpoint_ammessi() {
        let messaggio = |e: Option<&str>| controlla_endpoint(e).err().map(|e| e.messaggio.into_owned());
        assert_eq!(messaggio(Some("https://fcm.googleapis.com/fcm/send/x")), None);
        assert_eq!(messaggio(Some("https://web.push.apple.com/QG")), None);
        assert_eq!(messaggio(Some("https://FCM.googleapis.com:443/x")), None);
        assert_eq!(messaggio(Some("http://fcm.googleapis.com/x")).as_deref(), Some("Servizio di notifica non supportato"));
        assert_eq!(messaggio(Some("HTTPS://fcm.googleapis.com/x")).as_deref(), Some("Servizio di notifica non supportato"));
        assert_eq!(messaggio(Some("https://evilfcm.googleapis.com.example/x")).as_deref(), Some("Servizio di notifica non supportato"));
        assert_eq!(messaggio(Some("https://xfcm.googleapis.com/x")).as_deref(), Some("Servizio di notifica non supportato"));
        assert_eq!(messaggio(Some("https://fcm.googleapis.com:abc/x")).as_deref(), Some("Servizio di notifica non supportato"));
        assert_eq!(messaggio(Some("https://fcm.googleapis.com/a b")).as_deref(), Some("Sottoscrizione non valida"));
        assert_eq!(messaggio(Some(" ")).as_deref(), Some("Sottoscrizione non valida"));
        assert_eq!(messaggio(Some("fcm.googleapis.com/x")).as_deref(), Some("Servizio di notifica non supportato"));
        assert_eq!(messaggio(Some("a/b:c")).as_deref(), Some("Servizio di notifica non supportato"));
        assert_eq!(messaggio(Some("https:fcm.googleapis.com")).as_deref(), Some("Servizio di notifica non supportato"));
        assert_eq!(messaggio(Some("1https://fcm.googleapis.com/x")).as_deref(), Some("Sottoscrizione non valida"));
        assert_eq!(messaggio(None).as_deref(), Some("Sottoscrizione non valida"));
        let lungo = format!("https://fcm.googleapis.com/{}", "x".repeat(600));
        assert_eq!(messaggio(Some(&lungo)).as_deref(), Some("Sottoscrizione non valida"));
    }

    #[test]
    fn chiavi_di_programmazione() {
        assert_eq!(chiave(3, None), "3|*");
        assert_eq!(chiave(3, Some("  ")), "3|*");
        assert_eq!(chiave(3, Some("https://x")), "3|https://x");
    }
}
