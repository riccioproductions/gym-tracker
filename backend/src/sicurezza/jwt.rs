use chrono::Utc;
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct Dichiarazioni {
    sub: String,
    iat: i64,
    exp: i64,
}

pub struct ServizioJwt {
    algoritmo: Algorithm,
    codifica: EncodingKey,
    decodifica: DecodingKey,
    validazione: Validation,
    durata_secondi: i64,
}

impl ServizioJwt {
    pub fn nuovo(segreto: &str, durata_giorni: i64) -> Result<Self, String> {
        if segreto.chars().count() < 32 {
            return Err(
                "Manca il segreto JWT: imposta la variabile d'ambiente GYM_JWT_SEGRETO (almeno 32 caratteri casuali)."
                    .into(),
            );
        }
        let byte = segreto.as_bytes();
        let algoritmo = algoritmo_per_lunghezza(byte.len());
        let mut validazione = Validation::new(algoritmo);
        validazione.algorithms = vec![Algorithm::HS256, Algorithm::HS384, Algorithm::HS512];
        validazione.leeway = 0;
        Ok(Self {
            algoritmo,
            codifica: EncodingKey::from_secret(byte),
            decodifica: DecodingKey::from_secret(byte),
            validazione,
            durata_secondi: durata_giorni * 24 * 60 * 60,
        })
    }

    pub fn genera(&self, utente_id: i64) -> String {
        let ora = Utc::now().timestamp();
        let dichiarazioni = Dichiarazioni {
            sub: utente_id.to_string(),
            iat: ora,
            exp: ora + self.durata_secondi,
        };
        encode(&Header::new(self.algoritmo), &dichiarazioni, &self.codifica)
            .expect("la firma HMAC non può fallire")
    }

    pub fn leggi_utente_id(&self, token: &str) -> Option<i64> {
        decode::<Dichiarazioni>(token, &self.decodifica, &self.validazione)
            .ok()
            .and_then(|t| t.claims.sub.parse().ok())
    }
}

fn algoritmo_per_lunghezza(byte: usize) -> Algorithm {
    match byte {
        n if n >= 64 => Algorithm::HS512,
        n if n >= 48 => Algorithm::HS384,
        _ => Algorithm::HS256,
    }
}

#[cfg(test)]
mod test {
    use super::*;

    const SEGRETO: &str = "0123456789abcdef0123456789abcdef";

    #[test]
    fn rifiuta_segreto_corto() {
        assert!(ServizioJwt::nuovo("corto", 30).is_err());
    }

    #[test]
    fn andata_e_ritorno() {
        let jwt = ServizioJwt::nuovo(SEGRETO, 30).unwrap();
        assert_eq!(jwt.leggi_utente_id(&jwt.genera(42)), Some(42));
    }

    #[test]
    fn sceglie_algoritmo_come_jjwt() {
        assert_eq!(algoritmo_per_lunghezza(32), Algorithm::HS256);
        assert_eq!(algoritmo_per_lunghezza(48), Algorithm::HS384);
        assert_eq!(algoritmo_per_lunghezza(64), Algorithm::HS512);
        assert_eq!(algoritmo_per_lunghezza(100), Algorithm::HS512);
    }

    #[test]
    fn rifiuta_token_scaduto() {
        let jwt = ServizioJwt::nuovo(SEGRETO, -1).unwrap();
        assert_eq!(jwt.leggi_utente_id(&jwt.genera(42)), None);
    }

    #[test]
    fn rifiuta_altro_segreto() {
        let a = ServizioJwt::nuovo(SEGRETO, 30).unwrap();
        let b = ServizioJwt::nuovo("fedcba9876543210fedcba9876543210", 30).unwrap();
        assert_eq!(b.leggi_utente_id(&a.genera(42)), None);
    }

    #[test]
    fn accetta_token_hs256_firmato_esternamente() {
        let jwt = ServizioJwt::nuovo(SEGRETO, 30).unwrap();
        let ora = Utc::now().timestamp();
        let token = encode(
            &Header::new(Algorithm::HS256),
            &Dichiarazioni { sub: "7".into(), iat: ora, exp: ora + 60 },
            &EncodingKey::from_secret(SEGRETO.as_bytes()),
        )
        .unwrap();
        assert_eq!(jwt.leggi_utente_id(&token), Some(7));
    }
}
