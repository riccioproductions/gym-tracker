use sqlx::{MySqlConnection, MySqlPool};

pub async fn elimina(db: &MySqlPool, utente_id: i64) -> Result<(), sqlx::Error> {
    let mut tx = db.begin().await?;
    svuota_dati(&mut tx, utente_id).await?;
    for query in [
        "DELETE FROM peso_corporeo WHERE utente_id = ?",
        "DELETE FROM push_sottoscrizione WHERE utente_id = ?",
        "DELETE FROM utente_impostazioni WHERE utente_id = ?",
        "DELETE FROM utente WHERE id = ?",
    ] {
        sqlx::query(query).bind(utente_id).execute(&mut *tx).await?;
    }
    tx.commit().await
}

pub async fn svuota_dati(conn: &mut MySqlConnection, utente_id: i64) -> Result<(), sqlx::Error> {
    for query in [
        "DELETE se FROM serie_eseguita se JOIN allenamento a ON a.id = se.allenamento_id WHERE a.utente_id = ?",
        "DELETE x FROM allenamento_serie_extra x JOIN allenamento a ON a.id = x.allenamento_id WHERE a.utente_id = ?",
        "DELETE FROM allenamento WHERE utente_id = ?",
        "DELETE eg FROM esercizio_giorno eg JOIN giorno g ON g.id = eg.giorno_id JOIN scheda s ON s.id = g.scheda_id WHERE s.utente_id = ?",
        "DELETE g FROM giorno g JOIN scheda s ON s.id = g.scheda_id WHERE s.utente_id = ?",
        "DELETE FROM scheda WHERE utente_id = ?",
        "DELETE FROM esercizio WHERE utente_id = ?",
    ] {
        sqlx::query(query).bind(utente_id).execute(&mut *conn).await?;
    }
    Ok(())
}
