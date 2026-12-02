package com.riccioproductions.gymtracker.repository;

import com.riccioproductions.gymtracker.model.EsercizioGiorno;
import org.springframework.data.jpa.repository.JpaRepository;
import org.springframework.data.jpa.repository.Query;
import org.springframework.data.repository.query.Param;
import java.util.List;
import java.util.Optional;

public interface EsercizioGiornoRepository extends JpaRepository<EsercizioGiorno, Long> {

    // A parità di "ordine" decide l'id: l'elenco è sempre nello stesso ordine
    @Query("select e from EsercizioGiorno e where e.giorno.id = :giornoId order by coalesce(e.ordine, 0) asc, e.id asc")
    List<EsercizioGiorno> findByGiornoIdOrderByOrdineAsc(@Param("giornoId") Long giornoId);

    // Proprietario: giorno -> scheda -> utente
    Optional<EsercizioGiorno> findByIdAndGiornoSchedaUtenteId(Long id, Long utenteId);
}
