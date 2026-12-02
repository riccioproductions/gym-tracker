package com.riccioproductions.gymtracker.repository;

import com.riccioproductions.gymtracker.model.Giorno;
import jakarta.persistence.LockModeType;
import org.springframework.data.jpa.repository.JpaRepository;
import org.springframework.data.jpa.repository.Lock;
import org.springframework.data.jpa.repository.Query;
import org.springframework.data.repository.query.Param;
import java.util.List;
import java.util.Optional;

public interface GiornoRepository extends JpaRepository<Giorno, Long> {

    // A parità di "ordine" decide l'id: l'elenco è sempre nello stesso ordine
    @Query("select g from Giorno g where g.scheda.id = :schedaId order by coalesce(g.ordine, 0) asc, g.id asc")
    List<Giorno> findBySchedaIdOrderByOrdineAsc(@Param("schedaId") Long schedaId);

    // Il proprietario del giorno è il proprietario della sua scheda
    Optional<Giorno> findByIdAndSchedaUtenteId(Long id, Long utenteId);

    // Come sopra, ma blocca la riga del giorno fino a fine transazione: due modifiche dell'ordine non si intrecciano
    @Lock(LockModeType.PESSIMISTIC_WRITE)
    @Query("select g from Giorno g where g.id = :id and g.scheda.utente.id = :utenteId")
    Optional<Giorno> findForUpdate(@Param("id") Long id, @Param("utenteId") Long utenteId);
}
