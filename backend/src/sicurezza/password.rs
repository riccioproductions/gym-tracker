use crate::errore::ErroreApi;

const COSTO: u32 = 10;

pub async fn cifra(testo: String) -> Result<String, ErroreApi> {
    tokio::task::spawn_blocking(move || bcrypt::hash(testo, COSTO))
        .await
        .map_err(|_| ErroreApi::interno())?
        .map_err(|e| {
            tracing::error!("Cifratura bcrypt fallita: {e}");
            ErroreApi::interno()
        })
}

pub async fn corrisponde(testo: String, hash: String) -> bool {
    tokio::task::spawn_blocking(move || bcrypt::verify(testo, &hash).unwrap_or(false))
        .await
        .unwrap_or(false)
}

#[cfg(test)]
mod test {
    use super::*;

    const HASH_SPRING: &str = "$2a$10$dXJ3SW6G7P50lGmMkkmwe.20cQQubK3.HZWzG3YB1tlRy.fqvM/BG";

    #[tokio::test]
    async fn verifica_hash_di_spring() {
        assert!(corrisponde("password".into(), HASH_SPRING.into()).await);
        assert!(!corrisponde("Password".into(), HASH_SPRING.into()).await);
    }

    #[tokio::test]
    async fn andata_e_ritorno() {
        let hash = cifra("segreta123".into()).await.unwrap();
        assert!(hash.starts_with("$2b$10$"));
        assert!(corrisponde("segreta123".into(), hash).await);
    }
}
